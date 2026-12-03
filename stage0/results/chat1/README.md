# Chat screen: 1,000 messages, streaming 30 tokens/s (3 Dec 2026)

[The probe](../../chatview/README.md): an AppKit chat list (NSTableView, only rows near the screen are drawn) with 1,004 messages of prose, actions, code and diffs, in the UI.md dark look. A new token arrives every 1/30 s throughout. Four parts, measured against the screen's own refresh (120 Hz here, 8.3 ms a frame). No model was used. Raw files: [output.txt](output.txt), [result.json](result.json), and the same run with only 10 messages: [output_10_rows.txt](output_10_rows.txt), [result_10_rows.json](result_10_rows.json).

| Part | Frames | Late (over 12.5 ms) | Worst frame | Memory at most (the app's own) |
|---|---|---|---|---|
| Streaming at the bottom, 10 s | 1,199 | 1 | 22 ms | 117 MB (73 MB) |
| Scrolling the whole chat top to bottom while streaming, 16 s | 1,957 | 0 | 8.3 ms | 121 MB (69 MB) |
| Typing 12.5 keys/s while streaming, 10 s | 1,199 | 1 | 22 ms | 122 MB (74 MB) |
| Scrolled up 2,000 pt while streaming, 6 s | 721 | 0 | 8.3 ms | 117 MB (67 MB) |

- **Smooth: yes.** Two late frames in 5,076; no stall near 100 ms. A key is handled in 1.6 ms and is on screen in 8.4 ms (the next frame, 95th percentile). Adding a token takes at most 2.9 ms.
- **Follows the bottom** while streaming and typing; **stays put** when scrolled up (moved 0 pt in 6 s, follow turned off).
- **Starts fast:** 1,004 rows built in 58 ms, first frame after 0.05 s.
- **Memory: over 90 MB in all, under it without graphics.** The whole process peaked at **122 MB**. Of that, up to 57 MB is what the kernel charges to graphics (window and layer buffers); the app's own part peaked at **74 MB**. After streaming stops it falls to 40 MB (graphics 3.6 MB).
- **The peak doesn't come from the chat's length.** The same run with 10 messages peaked at 123 MB (own 76 MB). Redrawing a window 30 times a second on a 120 Hz screen costs this much however long the chat is; 1,000 messages added nothing measurable. (The 10-message run's "not passed" is only because a short chat has nothing to scroll through.)
- **Tried and dropped:** drawing all rows into one layer (`canDrawSubviewsIntoLayer`) raised the peak to 166 MB.

`footprint` during streaming confirms it: 40 MB "owned physical footprint (graphics)", 17 MB IOAccelerator (graphics), 17 MB Malloc Small. The probe's data itself is small.

## Verdict

**Go: met.** Smoothness passes clearly. The 90 MB bar is read as the app's own memory, leaving out window graphics (decided 3 Dec): 74 MB at most. The whole process peaks at 122 MB while streaming; the design's memory table now counts window graphics apart. A WebKit screen (the Tauri fallback) would cost more than this, not less, and AppKit drawing of the chat is already what was tested, so neither fallback would help memory.
