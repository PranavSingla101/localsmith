// Localsmith Stage 0, 3.4: copying a project before a command, and putting it back.
// Build: clang -O2 -o undo undo.c
//   undo whole SRC DST            one clonefile() of the whole folder
//   undo each SRC DST [SKIP,..]   walk, fclonefileat() each file, skip folders by name
//   undo copy SRC DST [SKIP,..]   walk, plain copy of each file (another disk: no clone)
//   undo scan DIR [hash]          one line per entry: path type mode size mtime ctime ino nlink xattrs [sha256]
//   undo restore PROJ CLONE UNDO PLAN   carry out a plan from plan.py, with the swap rules of files.rs
// Times are printed by the caller. Exit 0 on success; problems go to stderr.
#include <CommonCrypto/CommonDigest.h>
#include <copyfile.h>
#include <errno.h>
#include <fcntl.h>
#include <fts.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/attr.h>
#include <sys/clonefile.h>
#include <sys/stat.h>
#include <sys/xattr.h>
#include <unistd.h>

static char **skips; static int nskips;

static int skipped(const char *name) {
  for (int i = 0; i < nskips; i++) if (!strcmp(name, skips[i])) return 1;
  return 0;
}

static void split_skips(char *csv) {
  if (!csv) return;
  skips = calloc(64, sizeof *skips);
  for (char *t = strtok(csv, ","); t && nskips < 64; t = strtok(NULL, ",")) skips[nskips++] = t;
}

// Walks SRC and makes DST: folders made, links remade, files cloned (or copied).
static int walk_copy(const char *src, const char *dst, int clone) {
  char *roots[] = {(char *)src, NULL};
  FTS *f = fts_open(roots, FTS_PHYSICAL | FTS_NOCHDIR, NULL);
  if (!f) return perror("fts_open"), 1;
  size_t sl = strlen(src); int bad = 0; long n = 0;
  char out[4096], link[4096];
  for (FTSENT *e; (e = fts_read(f));) {
    if (e->fts_level > 0 && e->fts_info == FTS_D && skipped(e->fts_name)) { fts_set(f, e, FTS_SKIP); continue; }
    snprintf(out, sizeof out, "%s%s", dst, e->fts_path + sl);
    switch (e->fts_info) {
      case FTS_D:
        if (mkdir(out, 0700) && errno != EEXIST) { perror(out); bad++; }
        break;
      case FTS_DP: chmod(out, e->fts_statp->st_mode & 07777); break;
      case FTS_SL: case FTS_SLNONE: {
        ssize_t k = readlink(e->fts_path, link, sizeof link - 1);
        if (k < 0) { bad++; break; }
        link[k] = 0;
        if (symlink(link, out)) { perror(out); bad++; }
        break;
      }
      case FTS_F: {
        n++;
        if (clone) {
          int fd = open(e->fts_path, O_RDONLY | O_NOFOLLOW);
          if (fd < 0 || fclonefileat(fd, AT_FDCWD, out, CLONE_NOFOLLOW)) { perror(out); bad++; }
          if (fd >= 0) close(fd);
        } else if (copyfile(e->fts_path, out, NULL, COPYFILE_ALL | COPYFILE_NOFOLLOW)) { perror(out); bad++; }
        break;
      }
      default: break;  // fifos and devices: not copied
    }
  }
  fts_close(f);
  fprintf(stderr, "%ld files, %d problems\n", n, bad);
  return bad != 0;
}

static void sha(const char *path, char *hex) {
  unsigned char buf[1 << 16], md[CC_SHA256_DIGEST_LENGTH];
  CC_SHA256_CTX c; CC_SHA256_Init(&c);
  int fd = open(path, O_RDONLY | O_NOFOLLOW); ssize_t k;
  if (fd >= 0) { while ((k = read(fd, buf, sizeof buf)) > 0) CC_SHA256_Update(&c, buf, (CC_LONG)k); close(fd); }
  CC_SHA256_Final(md, &c);
  for (int i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) sprintf(hex + 2 * i, "%02x", md[i]);
}

static int scan(const char *dir, int hash) {
  char *roots[] = {(char *)dir, NULL};
  FTS *f = fts_open(roots, FTS_PHYSICAL | FTS_NOCHDIR, NULL);
  if (!f) return 1;
  size_t dl = strlen(dir); char hex[65], names[4096];
  for (FTSENT *e; (e = fts_read(f));) {
    if (e->fts_info == FTS_DP || e->fts_level == 0) continue;
    struct stat *s = e->fts_statp;
    char t = e->fts_info == FTS_D ? 'd' : (e->fts_info == FTS_SL || e->fts_info == FTS_SLNONE) ? 'l' : e->fts_info == FTS_F ? 'f' : 'o';
    ssize_t xl = listxattr(e->fts_path, names, sizeof names, XATTR_NOFOLLOW);
    hex[0] = '-'; hex[1] = 0;
    if (hash && t == 'f') sha(e->fts_path, hex);
    if (hash && t == 'l') { ssize_t k = readlink(e->fts_path, names, sizeof names - 1); names[k < 0 ? 0 : k] = 0; snprintf(hex, sizeof hex, "%s", names); }
    printf("%s\t%c\t%o\t%lld\t%ld.%09ld\t%ld.%09ld\t%llu\t%u\t%zd\t%s\n", e->fts_path + dl + 1, t, s->st_mode & 07777,
           (long long)s->st_size, s->st_mtimespec.tv_sec, s->st_mtimespec.tv_nsec, s->st_ctimespec.tv_sec,
           s->st_ctimespec.tv_nsec, (unsigned long long)s->st_ino, s->st_nlink, xl < 0 ? 0 : xl, hex);
  }
  fts_close(f);
  return 0;
}

// Puts one entry back from the clone, as files.rs `restore` does for one file: refuse a
// second name, make the new version beside it, swap, keep what came out in UNDO.
static int put(const char *proj, const char *cl, const char *undo, const char *rel, long *kept) {
  char p[4096], c[4096], tmp[4096], u[4096];
  snprintf(p, sizeof p, "%s/%s", proj, rel); snprintf(c, sizeof c, "%s/%s", cl, rel);
  struct stat ps, cs;
  if (lstat(c, &cs)) return fprintf(stderr, "no copy: %s\n", rel), 1;
  int here = lstat(p, &ps) == 0;
  if (S_ISDIR(cs.st_mode)) {
    if (here && S_ISDIR(ps.st_mode)) return chmod(p, cs.st_mode & 07777), 0;
    if (!here) return mkdir(p, cs.st_mode & 07777) ? (perror(p), 1) : 0;
  }
  if (here && S_ISREG(ps.st_mode) && ps.st_nlink > 1) return fprintf(stderr, "hard link, refused: %s\n", rel), 2;
  snprintf(tmp, sizeof tmp, "%s.localsmith-undo-%d", p, getpid());
  if (clonefile(c, tmp, CLONE_NOFOLLOW)) {
    if (errno != ENOTSUP && errno != EXDEV) return perror(tmp), 1;
    if (copyfile(c, tmp, NULL, COPYFILE_ALL | COPYFILE_NOFOLLOW)) return perror(tmp), 1;  // another disk
  }
  if (!here) {
    if (renamex_np(tmp, p, RENAME_EXCL)) return perror(p), unlink(tmp), 1;
    return 0;
  }
  if (renamex_np(tmp, p, RENAME_SWAP)) { perror(p); unlink(tmp); rmdir(tmp); return 1; }
  snprintf(u, sizeof u, "%s/%ld", undo, (*kept)++);
  if (rename(tmp, u)) { perror(u); return 1; }  // another disk: the old version can't be moved here
  return 0;
}

// Takes away what the command made: one move into UNDO (a whole new folder is one move).
static int drop(const char *proj, const char *undo, const char *rel, long *kept) {
  char p[4096], u[4096];
  snprintf(p, sizeof p, "%s/%s", proj, rel); snprintf(u, sizeof u, "%s/%ld", undo, (*kept)++);
  struct stat s;
  if (lstat(p, &s)) return 0;
  if (S_ISREG(s.st_mode) && s.st_nlink > 1) return fprintf(stderr, "hard link, refused: %s\n", rel), 2;
  if (rename(p, u)) return perror(p), 1;
  return 0;
}

static int restore(const char *proj, const char *cl, const char *undo, const char *planf) {
  FILE *pf = fopen(planf, "r");
  if (!pf) return perror(planf), 1;
  char line[4200]; long kept = 0; int bad = 0, refused = 0, n = 0;
  while (fgets(line, sizeof line, pf)) {
    line[strcspn(line, "\n")] = 0;
    if (strlen(line) < 6) continue;
    int r = !strncmp(line, "put\t", 4) ? put(proj, cl, undo, line + 4, &kept)
          : !strncmp(line, "drop\t", 5) ? drop(proj, undo, line + 5, &kept) : 1;
    n++; if (r == 2) refused++; else if (r) bad++;
  }
  fclose(pf);
  int dfd = open(proj, O_RDONLY); if (dfd >= 0) { fsync(dfd); close(dfd); }
  fprintf(stderr, "%d steps, %d refused, %d failed, %ld kept\n", n, refused, bad, kept);
  return bad ? 1 : refused ? 3 : 0;
}

int main(int argc, char **argv) {
  if (argc < 3) return fprintf(stderr, "see the top of undo.c\n"), 2;
  const char *m = argv[1];
  if (!strcmp(m, "whole") && argc == 4) return clonefile(argv[2], argv[3], CLONE_NOFOLLOW) ? (perror("clonefile"), 1) : 0;
  if ((!strcmp(m, "each") || !strcmp(m, "copy")) && argc >= 4) {
    split_skips(argc > 4 ? argv[4] : NULL);
    if (mkdir(argv[3], 0700) && errno != EEXIST) return perror(argv[3]), 1;
    return walk_copy(argv[2], argv[3], m[0] == 'e');
  }
  if (!strcmp(m, "scan")) return scan(argv[2], argc > 3);
  if (!strcmp(m, "restore") && argc == 6) return restore(argv[2], argv[3], argv[4], argv[5]);
  return fprintf(stderr, "see the top of undo.c\n"), 2;
}
