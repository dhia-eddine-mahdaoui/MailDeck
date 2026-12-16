# MailDeck

MailDeck is a Windows desktop inspector for newsletter HTML and delivered EML files. This early build checks source and compares messages offline. It never opens a mailbox, follows a link or renders live email HTML.

## Run

Build with Rust 1.91.0 and the Visual Studio C++ build tools on x64 Windows.

```powershell
cargo build --locked --release
.\target\release\maildeck.exe
```

Start with the bundled Winter dispatch sample. Select a finding to jump to its source line and see a suggested fix. Select a client to filter findings. Client panels show static rules for Classic Outlook, New Outlook, Gmail web, Gmail Android, Gmail iOS and Apple Mail iOS. Several profiles share rules. A zero count leaves compatibility unknown.

- **Open file** or drop one UTF-8 HTML or EML file to replace A. Open a second file with **Add / replace B**. Replacing a message discards its capture and notes.
- **Compare A/B** lets you rename the two variants and compare decoded HTML, MIME summaries, text or normalized markup. Minus lines belong to A and plus lines to B. The structural view reduces text and tracking noise. It may retain sensitive identifiers. Treat the whole workspace as private.
- **Images** shows supported PNG and JPEG parts with Content-ID in EML. **Evidence** attaches one user-supplied screenshot to each message. Record the build and viewing conditions manually. Verify those details after replacing a capture.
- **Export report** writes HTML or JSON with all profile findings and message and capture hashes. Names, source, headers, screenshots and manual metadata stay out of the report. Hashes can identify matching files. Review before sharing.
- **Clear session** restores the sample. Closing the app discards the session. The app has no workspace persistence.

Ctrl+O opens A, Ctrl+F searches source by line, Ctrl+R repeats checks on the loaded copy, Ctrl+E opens export, and F6 cycles views.

## Scope and limits

This build uses a native eframe window and native file dialogs. It uses no browser, web server or remote asset loader. There is no live rendering, dark-mode simulation, automatic device capture or visual pixel diff. Do not enable live message rendering until an isolated worker and process-tree network tests are in place.

The parser runs in process. Use trusted test files while input hardening and fuzzing remain incomplete. Imports are limited to 10 MiB, 128 MIME parts and 512 headers. Nested mail and recognized archives are rejected. Findings are capped at 100 per message. Structural summaries are limited to 64 KiB. Text comparison has size and time limits. CSS checks are heuristic and stylesheet findings refer to the block. There is no validated client compatibility dataset, deliverability test or guarantee of identical layout.

The Windows executable is unsigned. Installer signing, independent accessibility and DPI checks, real-client validation and network monitoring are outstanding.

## Verify

```powershell
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
```
