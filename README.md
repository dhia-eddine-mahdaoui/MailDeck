# MailDeck 0.2

A native Rust workspace for inspecting newsletters on Windows. It runs offline without a browser, local web server, mailbox or account.

## First inspection

Open maildeck.exe and try the built-in Form & Field sample. Choose **Import** or drop a UTF-8 HTML or EML file. The dropdown also imports a second send, selected local images and screenshot evidence. An optional first and second path on the command line open a single file or a comparison.

- **Clients & devices** shows the enabled previews. Use the client menu to select profiles and the layout controls to switch between single, side-by-side and grid views. Double-click a preview header to isolate it. Fit shrinks large documents to the available width and centers smaller ones at actual size. The zoom control applies to all panes.
- **Compare** opens provider comparison. Give A and B descriptive names in the lower dock. Move between changes with Prev and Next. HTML and attribute differences can highlight the corresponding line in each preview. Text, MIME and structural summaries have independent line numbers. Tracking is a heuristic based on URL query strings and possible pixels.
- **Issues** opens the lower inspection dock. Select a finding or click newsletter content to inspect the matching source line. The inspector shows the proposed fix and affected profiles. Use the review checkbox to track work during the session.
- **Screenshots** accepts one local PNG or JPEG per message. Enter viewing conditions manually. Use a preview’s three-dot menu to substitute a user-supplied capture. Pixel comparison requires equal image dimensions and matching entered conditions. Overlay compares the images as supplied, without alignment correction. Pixel difference is limited to 4 MP.
- **Exports** writes redacted HTML or JSON. Reports contain all profile findings, source lines, message sizes and message and screenshot hashes. They omit message text, filenames, addresses, URLs from messages, provider labels, screenshots and manual notes. Identical files have matching hashes. Review reports before sharing.

## Limits of the evidence

Simulated views draw a bounded, inert Rust representation of decoded text, selected inline styles and images. Elements are stacked vertically. Widths follow the selected preset. Classic Outlook demonstrates loss of CSS button styling. Dark email mode approximates color inversion. Profiles share this layout model. Tables, full CSS, media queries, fonts and actual email-client service policies are not reproduced. Simulations can differ materially from received mail. Source highlights are line-based and can be ambiguous for minified or multi-element lines. Passing checks does not establish compatibility, link health or delivery.

Imported screenshots are user-supplied and are never independently verified. There is no automated client capture, remote image loading or live HTML execution. Message-supplied paths are never opened. EML images use Content-ID. For HTML use **Import > Attach local images** to choose PNG or JPEG files explicitly. Match the exact bare filename or a filename prefixed with ./ in the source.

The parser runs in process. Use trusted test files pending independent security testing. Messages are limited to 10 MiB, 128 MIME parts and 512 headers. Nested messages and recognized archives are rejected. Findings are capped at 100 per message. The preview reads at most 2 MB of HTML, 12,000 tokens and 64 nesting levels. Individual long text runs can be shortened. Source display limits each line to 16 KiB. Use Edit > Copy decoded source for the full body. Structural summaries are limited to 64 KiB. Comparison has size and time limits. Keep sensitive data out of the clipboard.

## Session and controls

Only appearance and workspace preferences persist in %LOCALAPPDATA%\MailDeck\preferences.json. Recent paths and document contents are session-only. Closing or clearing the session discards captures, manual labels and review state. Exported files remain on disk.

| Keys | Action |
| --- | --- |
| Ctrl+O / Ctrl+E | Import / export |
| Ctrl+F / Ctrl+R | Find in source / recheck loaded copy |
| Ctrl+B / Ctrl+I / Ctrl+J | Explorer / inspector / issues dock |
| F6 / F11 / Esc | Cycle views / full screen / leave full screen |

## Build and test

Use Rust 1.91.0 and the Visual Studio C++ build tools on x64 Windows.

```powershell
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
.\target\release\maildeck.exe
```

The portable executable is unsigned. Installer signing, independent accessibility and DPI audits, full network monitoring, parser isolation and real-client validation remain outstanding.
