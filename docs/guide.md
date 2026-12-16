# MailDeck user guide

A native Rust workspace for inspecting newsletters on Windows. The inspector runs offline by default. The optional [Mail.tm](https://mail.tm/) inbox, **Show images**, and opening real mail clients are separate opt-ins.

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

### Automatic previews

Import a message once. MailDeck starts a local headless Edge or Chrome process for each selected layout, one at a time. No client account, subscription or screenshots are required. Install Edge or Chrome in its standard Windows location. No browser extensions or drivers are required.

- **Gmail web** uses a 640 px viewport and a subset of [Google's documented CSS restrictions](https://developers.google.com/workspace/gmail/design/css). Mobile profiles apply those rules at 360 or 390 px. Examples include filtering unsupported positioning, negative margins, body stylesheets, font imports and selected selectors, and limiting head styles to 16,384 characters. Gmail image proxying, full sanitization, account differences, mobile app behavior and dark mode are outside this model.
- **New Outlook · fallback test** uses Chromium at 640 px to check readability if a layer is lost. It drops CSS gradient and shadow effects and suppresses separate inline background images on links, spans and divs over table cell artwork. Primary table artwork and solid background colors stay in place. This is a deliberate failure scenario. Some Outlook versions can display these effects. [New Outlook uses WebView2](https://learn.microsoft.com/microsoft-365-apps/outlook). This layout does not run Microsoft's service or its proprietary transformations. Both desktop layouts can match.
- Apple Mail's slot offers a generic 390 px mobile web layout. The Windows renderer cannot run iOS WebKit. Classic Outlook requires a capture because Chromium does not reproduce Word.
- Enable **Show images** once per message to allow public HTTPS image requests, or use embedded and explicitly attached images offline. Changes regenerate the previews. The bottom bar shows the loaded count. The failed image menu reports HTTP status, blocked redirects, size limits and decoding errors, with an option to retry. Source images are limited to 16 MP and 8192 pixels per side.
- **Pixel difference** compares the two desktop layouts for one message or the selected profile across two sends. It marks extra height in orange. These are local layout differences. If both sides have captures, the capture comparison takes precedence.
- **View → Captures only** hides automatic layouts. A screenshot overrides the browser preview for its slot. Clear it from **Screenshots** to restore automatic rendering.

MailDeck reconstructs allowed HTML and CSS with a tokenizer and a restricted CSS parser. It omits scripts, embedded documents, navigation, external stylesheets and web fonts. A sandboxed frame and a content security policy restrict the message to inline styles and in-memory image data. Browser input and screenshots are written in a fresh temporary folder per render, removed on normal completion. A crash can leave temporary files. The browser runs with a fresh profile. Background browser services may have their own network policies. The HTML limit is 2 MB and 40,000 tokens. The viewport is up to 8192 px tall. Long documents are flagged when the end marker is missing. Unusual CSS, viewport-relative heights and animations can differ.

### Real client captures

The pane menu offers optional checks against the actual client. The default automatic view works without opening either mailbox.

1. **Find in Gmail** opens the default browser after confirmation. For supported EML Message-IDs the browser searches the signed-in mailbox using [Gmail's rfc822msgid operator](https://support.google.com/mail/answer/7190). This supplies the ID to Google. If the sent copies have different IDs, find the delivered message by subject. MailDeck never uploads an EML to Gmail or signs in.
2. **Open in New Outlook** hands a temporary EML copy to the [installed Windows app](https://support.microsoft.com/en-gb/outlook/mail/open-eml-msg-and-oft-files-in-new-outlook-and-outlook-on-the-web) after confirmation. It uses Windows file activation targeting the Outlook package. The temporary file is removed on document disposal when possible. Crashes or locks can leave it behind. For delivery testing open the actual delivered copy. Outlook can contact its services and load images independently.
3. Leave the message visible in an unminimized window. For Gmail, make the correct tab active. Select **Capture window** in the corresponding pane, choose the browser or Outlook window, drag around the message, and confirm the crop. The preview includes the entire selected window until accepted or cancelled. Only the crop is retained in the session. Check the sender, content and crop manually. Window titles, executable names and screenshots do not authenticate the message. Browser and Outlook privacy settings still apply.
4. Use the pane menu to recapture after scrolling or changing settings. A capture is one visible region. MailDeck does not scroll or stitch automatically. If a protected window is blank, choose **Attach screenshot** and import a local PNG or JPEG. Use 100% zoom for native pixels. Other device profiles accept imported captures. Classic Outlook also supports Windows capture.
5. **Pixel difference** compares matching-size Gmail and New Outlook captures for a single message. It reports raw RGBA differences with no alignment or color correction. For two sends, choose a screenshot in each message's **Screenshots** view and enter matching conditions. Pixel difference supports up to 4 MP. Captures support up to 16 MP each and 24 MP per message.
6. To review two saved regions directly, run `maildeck.exe --review message.eml gmail.png x,y,width,height outlook.png x,y,width,height`. Coordinates are in original image pixels from the top left. Imported regions are labeled as imports. Region hashes cover little-endian width and height followed by RGBA pixels. Full imports use file hashes.

### Source inspection

- **Source layout** opens a separate, simplified local view. It has no mail client identity. Click a displayed element to inspect a matching source line. **Show images** here can request remote images after confirmation. Image hosts may see the IP address and record an open. Disable it to hide downloaded images and stop new requests. The in-memory cache is per message. This setting does not affect real mail clients or their captures.
- **Compare** opens two sends. Use the lower dock to inspect HTML, MIME and structural differences. **Issues** lists static findings. These do not establish a rendering failure.

- **Exports** writes redacted HTML or JSON. Reports contain all profile findings, source lines, message sizes and message and screenshot hashes. They omit message text, filenames, addresses, URLs from messages, provider labels, screenshots and manual notes. Identical files have matching hashes. Review reports before sharing.

## Limits of the evidence

Source layout supports a subset of HTML, tables and responsive CSS. Client-specific rendering, scripts and remote fonts are excluded. Static source highlights can be ambiguous on minified lines. For offline assets, use embedded Content-ID images or attach local PNG and JPEG files by filename. Linked images support HTTPS PNG, JPEG, WebP and GIF first frames.

The parser runs in process. Use trusted test files pending independent security testing. Messages are limited to 10 MiB, 128 MIME parts and 512 headers. Nested messages and recognized archives are rejected. Findings are capped at 100 per message. The simplified source layout reads at most 2 MB of HTML, 12,000 tokens and 64 nesting levels. Individual long text runs can be shortened. Source display limits each line to 16 KiB. Use Edit > Copy decoded source for the full body. Structural summaries are limited to 64 KiB. Comparison has size and time limits. Keep sensitive data out of the clipboard.

## Session and controls

Only appearance and workspace preferences are intentionally saved in %LOCALAPPDATA%\MailDeck\preferences.json. Recent paths and document contents are session-only. Closing or clearing the session discards captures, manual labels and review state. Exported files remain on disk.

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
cargo test --locked --release live_browser -- --ignored
cargo build --locked --release
.\target\release\maildeck.exe
```

The portable executable is unsigned. Installer signing, independent accessibility and DPI audits, full network monitoring, parser isolation and cross-version client validation remain outstanding.
