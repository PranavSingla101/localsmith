// Stage 0.8: files kept only in iCloud. Can the core see one without downloading it, refuse to download it,
// and save by swap once you allow it?   icloud <file> <folder> <mode>
//   mode "look":  stat, list the folder, try to read with downloading turned off. Prints one line per check.
//   mode "fetch": allow downloading, read the file, then save by swap (renameatx_np RENAME_SWAP).
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <dirent.h>
#include <sys/stat.h>
#include <sys/resource.h>
#include <stdio.h>

#ifndef SF_DATALESS
#define SF_DATALESS 0x40000000
#endif
#ifndef IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES
#define IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES 3
#define IOPOL_MATERIALIZE_DATALESS_FILES_OFF 1
#define IOPOL_MATERIALIZE_DATALESS_FILES_ON 2
#endif
#ifndef RENAME_SWAP
#define RENAME_SWAP 0x00000002
#endif
int renameatx_np(int, const char *, int, const char *, unsigned int);

static void flags(const char *label, const char *p) {
    struct stat st;
    if (lstat(p, &st) != 0) { printf("%s: stat error %d\n", label, errno); return; }
    printf("%s: dataless=%d size=%lld blocks=%lld\n", label, (st.st_flags & SF_DATALESS) != 0, (long long)st.st_size, (long long)st.st_blocks);
}

int main(int argc, char **argv) {
    if (argc < 4) return 2;
    const char *file = argv[1], *dir = argv[2], *mode = argv[3];
    if (!strcmp(mode, "look")) {
        if (setiopolicy_np(IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES, IOPOL_SCOPE_PROCESS, IOPOL_MATERIALIZE_DATALESS_FILES_OFF) != 0)
            printf("policy: error %d\n", errno);
        flags("file before", file); flags("folder before", dir);
        DIR *d = opendir(dir); int n = 0;
        if (!d) printf("list: error %d (%s)\n", errno, strerror(errno));
        else { struct dirent *e; while ((e = readdir(d))) n++; closedir(d); printf("list: ok, %d entries\n", n); }
        int fd = open(file, O_RDONLY | O_NOFOLLOW);
        if (fd < 0) printf("open: error %d (%s)\n", errno, strerror(errno));
        else {
            char buf[64]; ssize_t r = read(fd, buf, sizeof buf);
            if (r < 0) printf("read: error %d (%s)\n", errno, strerror(errno)); else printf("read: %zd bytes\n", r);
            close(fd);
        }
        flags("file after", file); flags("folder after", dir);
        return 0;
    }
    if (!strcmp(mode, "fetch")) {
        setiopolicy_np(IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES, IOPOL_SCOPE_PROCESS, IOPOL_MATERIALIZE_DATALESS_FILES_ON);
        int fd = open(file, O_RDONLY); char buf[4096]; ssize_t r = fd < 0 ? -1 : read(fd, buf, sizeof buf - 1);
        if (r < 0) { printf("read: error %d (%s)\n", errno, strerror(errno)); return 1; }
        buf[r] = 0; close(fd); printf("read: %zd bytes, starts \"%.20s\"\n", r, buf); flags("file after reading", file);
        char tmp[4096]; snprintf(tmp, sizeof tmp, "%s/.localsmith-new", dir);
        int w = open(tmp, O_WRONLY | O_CREAT | O_EXCL, 0644);
        const char *text = "edited by the swap test\n";
        if (w < 0 || write(w, text, strlen(text)) < 0 || fsync(w) != 0) { printf("temp: error %d\n", errno); return 1; }
        close(w);
        if (renameatx_np(AT_FDCWD, tmp, AT_FDCWD, file, RENAME_SWAP) != 0) { printf("swap: error %d (%s)\n", errno, strerror(errno)); unlink(tmp); return 1; }
        printf("swap: ok\n");
        fd = open(tmp, O_RDONLY); r = read(fd, buf, sizeof buf - 1); buf[r < 0 ? 0 : r] = 0; close(fd);
        printf("old copy: %zd bytes, starts \"%.20s\"\n", r, buf);
        fd = open(file, O_RDONLY); r = read(fd, buf, sizeof buf - 1); buf[r < 0 ? 0 : r] = 0; close(fd);
        printf("file now: \"%.23s\"\n", buf);
        unlink(tmp);
        return 0;
    }
    return 2;
}
