# Keeper test, run 1 (24 Nov 2026): STOPPED BY ITS OWN SAFETY CHECK

**Nothing of yours was ended.** Before ending anything, the keeper listed what it thought was its own. The list should have been empty and wasn't, so the script stopped.

**Cause (found afterwards by listing only):** 12 macOS background services, such as NotificationCenter and sharingd, are sandboxed loosely and may write almost anywhere. "Sandboxed and may write our folder" matched them.

**What it shows:** the first idea was wrong. Without the safety check, the keeper would have ended those services. macOS usually restarts them, but that's exactly the harm the check is for.

**Fix:** a program must also **not** be allowed to write the folder beside ours. Listing again showed 0 matches, six times over about 10 seconds. That proves it no longer matches other programs here. **It doesn't prove it finds its own**; that needs test 2.

**A rule for the real keeper:** before ending anything, it compares with a list taken just before the command started. Anything already running then is never ended.

**Clean-up:** checked. Nothing left behind. The two "Killed" lines in the output are the test ending its own bystanders.
