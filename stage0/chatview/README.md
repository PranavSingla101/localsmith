# Chat screen probe (Stage 0.6)

A small AppKit app: a 1,000-message chat (prose, actions, code, diffs; UI.md's dark look, 760 pt column, diffs over 40 lines folded) with a message box that grows from 1 to 8 lines. A new token is added every 1/30 s.

    swift build -c release
    .build/release/ChatProbe                          # a window to try by hand
    .build/release/ChatProbe measure OUT.json         # measures four parts by itself, writes OUT.json and quits

`measure` runs: streaming at the bottom (10 s), scrolling the whole chat top to bottom while streaming, typing 12.5 keys/s while streaming (10 s), and scrolled up 2,000 pt while streaming (6 s). It times every frame from the screen's refresh (CADisplayLink), each token's update and each key, and samples memory 4 times a second: the whole process (`phys_footprint`) and the part the kernel charges to graphics.

Settings for trying things: `PROBE_ROWS=N` (messages; default 1000), `PROBE_FLAT=1` (draw all rows into one layer).

Files: `Chat.swift` (look, messages, the made-up chat), `Window.swift` (the list, the message box, the window), `main.swift` (streaming and measuring). Result: [chat1](../results/chat1/README.md).
