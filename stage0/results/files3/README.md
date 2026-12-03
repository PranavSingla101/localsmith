# File saving, the last two checks: iCloud-only files and the Documents permission (3 Dec 2026): PASSED

No model, sandbox or network of ours was used. Programs: [icloud.c](../../files/icloud.c) and [tcc/](../../files/tcc/). Raw lines from the permission test: [tcc_result.txt](tcc_result.txt).

## iCloud-only files

A test folder in your iCloud Drive with one small file, uploaded, then made cloud-only with `brctl evict`. Deleted afterwards (from iCloud too).

| Check | Result |
|---|---|
| Spot a cloud-only file without opening it | Yes: `stat` shows the `dataless` flag (size kept, 0 blocks on disk) |
| Read it with downloading turned off for the process (`setiopolicy_np`, materialise off) | **Refused**, error 11 ("Resource deadlock avoided"); still cloud-only afterwards |
| Read it with no such setting (plain `head`) | **Downloaded silently**, so the setting is required |
| List its folder with downloading off | Works; listing doesn't download anything |
| Evict a whole folder | Its files go cloud-only; the folder itself stays listed locally |
| After you allow downloading: read, then save by swap (`RENAME_SWAP`) | Works; the old version comes out whole for the undo copy |
| Does the swapped file upload? | Yes, within about 9 s; downloaded again, it's the new text |
| Move the old version out of iCloud Drive to the undo folder by rename | Works (same disk) |

## The Documents permission

A tiny app (`com.localsmith.tccprobe`) signed with your Apple Development certificate. It lists and reads one test file in `~/Documents`, then starts a helper inside its bundle, the way the app will start the core, which does the same. Started with `open`, as Finder would.

| Build | Asked? | App | Helper |
|---|---|---|---|
| v1, Apple Development certificate | **Yes, once** (you clicked Allow; 2.8 s) | Read it | Read it, no prompt of its own |
| v2, code changed, same certificate | **No** | Read it | Read it |
| v3, ad-hoc signed (no certificate) | **Yes, again** (2.6 s) | Read it | Read it |

The certificate-signed app's identity is "this bundle id, signed by this certificate", so a rebuild keeps the permission. An ad-hoc build's identity is its exact code, so every build asks again. The core inherits the app's permission. Clean-up: the test app's permission was reset with `tccutil`, and the test folder and app were deleted.

## Verdict

**Go: met.** Every promise in Backend 2, section 1, holds, with these details now in the design:
- The core turns off iCloud downloading for its whole process when it starts. Without that, any read downloads the file silently. A read that's refused with error 11 means "in iCloud only": it's shown and asked about, never retried on its own.
- Localsmith is always signed with your Apple Development certificate, never ad-hoc, so updates don't ask again. The core started by the app shares its permission.

**Not tested:** a file evicted between the agent reading it and saving it (the swap would download it first); iCloud with no network; another Apple ID or certificate.
