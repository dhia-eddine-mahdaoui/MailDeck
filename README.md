# MailDeck 0.5

A native Rust workspace for inspecting newsletters on Windows. The inspector runs offline by default. The optional [Mail.tm](https://mail.tm/) inbox and **Show images** are separate opt-ins.

## Receive a test send

1. Open **Temporary inbox** (Ctrl+M) or start with `maildeck.exe --inbox`. Opening the screen alone does not start a connection.
2. Choose **Create temporary address** and **Copy address**. MailDeck creates a temporary Mail.tm account with random credentials held in memory. No personal login, domain, API key or SMTP changes are needed.
3. Paste the address into your newsletter platform’s normal test-send field. Use synthetic data only. Mail.tm receives and stores the entire email. Some platforms block disposable domains.
4. Return to **Inbox**. The latest page of up to 30 messages refreshes every 10 seconds. **Pause** stops automatic checks after the current request. **Refresh** checks once. Choose **Inspect A** for a recognized message. Send another version and choose **Compare as B** to compare the delivered sources. A received email is delivery evidence, not a client screenshot.
5. Use **Delete inbox** before leaving. Imported messages remain local until the session ends. Normal exit also requests deletion. If deletion fails, retry before closing. A forced exit, failed connection or crash can leave the remote account behind and MailDeck cannot recover its credentials.

MailDeck sends no local files to the provider. Inbox HTTPS requests are restricted to api.mail.tm and redirects are disabled. The app retrieves only the selected message source for inspection. Linked images are blocked by default. Service availability and delivery are outside MailDeck’s control. For confidential content use offline import.

The receiver implements a Rust provider interface. The default adapter follows the [Mail.tm API documentation](https://docs.mail.tm/). No other provider is contacted. The optional live test creates and deletes an empty temporary mailbox. Run it explicitly with `cargo test --release live_lifecycle -- --ignored`.

## First inspection

Open maildeck.exe and try the built-in Form & Field sample. Choose **Import** or drop a UTF-8 HTML or EML file. The dropdown also imports a second send, selected local images and screenshot evidence. An optional first and second path on the command line open a single file or a comparison.

- **Show images** in the toolbar or **View** menu asks once per open newsletter before contacting image servers. Requests can reveal your IP address and register an open. Turn it off to hide downloaded images and stop further requests. A request already in progress may finish. Images stay in memory until the newsletter closes. Each send has its own toggle. The status bar shows progress. Public HTTPS images and inline backgrounds support PNG, JPEG, GIF and WebP (first frame), up to 64 URLs, 16 MP and 4096 pixels per side per source image, reduced to at most 4 MP per preview and 24 MP total. Fonts and scripts stay blocked.
- **Clients & devices** shows the enabled previews. Use the client menu to select profiles and the layout controls to switch between single, side-by-side and grid views. Double-click a preview header to isolate it. Fit shrinks large documents to the available width and centers smaller ones at actual size. The zoom control applies to all panes.
- **Compare** opens provider comparison. Give A and B descriptive names in the lower dock. Move between changes with Prev and Next. HTML and attribute differences can highlight the corresponding line in each preview. Text, MIME and structural summaries have independent line numbers. Tracking is a heuristic based on URL query strings and possible pixels.
- **Issues** opens the lower inspection dock. Select a finding or click newsletter content to inspect the matching source line. The inspector shows the proposed fix and affected profiles. Use the review checkbox to track work during the session.
- **Screenshots** accepts one local PNG or JPEG per client profile per message, up to 16 MP each and 24 MP per message. Choose **Compare > Captures only** to hide all simulations. Open the same send in each real client and take a screenshot of the message area. Select **Attach screenshot…** in the corresponding pane, import the file and enter viewing conditions manually. Return to **Clients & devices**. Use 100% zoom to inspect the original pixels. Captures stay in this session. Findings still come from the source. Pixel comparison requires equal image dimensions and matching entered conditions. Overlay compares the images as supplied, without alignment correction. Pixel difference is limited to 4 MP.
- **Exports** writes redacted HTML or JSON. Reports contain all profile findings, source lines, message sizes and message and screenshot hashes. They omit message text, filenames, addresses, URLs from messages, provider labels, screenshots and manual notes. Identical files have matching hashes. Review reports before sharing.

## Limits of the evidence

Simulated views draw a bounded, inert Rust representation of decoded text, selected inline styles and images. Arabic text uses local fonts with shaping and bidirectional layout. Simple table rows, percentage widths and a subset of responsive CSS follow the selected preset. Classic Outlook demonstrates loss of CSS button styling. Dark email mode approximates color inversion. Profiles share this layout model. Complex tables, CSS inheritance, remote fonts, client sanitization and rendering engines are not fully reproduced. Simulations can differ materially from received mail. Source highlights are line-based and can be ambiguous for minified or multi-element lines. Passing checks does not establish compatibility, link health or delivery.

Imported screenshots are user-supplied and are never independently verified. There is no automated client capture or live HTML execution. Message-supplied paths are never opened. EML images use Content-ID. For linked images use **Import > Attach local images** to choose PNG or JPEG files explicitly. Match the filename at the end of the image URL. Check for duplicate filenames across different folders or hosts.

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
