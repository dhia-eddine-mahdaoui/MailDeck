<div align="center">

# MailDeck

**Catch the newsletter bug before your readers do.**

Rust &nbsp; · &nbsp; Windows x64 &nbsp; · &nbsp; Offline by default &nbsp; · &nbsp; [MIT](LICENSE)

[Watch the 83-second walkthrough](docs/media/maildeck.mp4) &nbsp; / &nbsp; [Quick start](#quick-start) &nbsp; / &nbsp; [Connect Claude Code](docs/mcp.md) &nbsp; / &nbsp; [User guide](docs/guide.md)

[![MailDeck opens line 8. A simulated Claude Code session fixes the gradient issue and retests the email.](docs/media/maildeck.gif)](docs/media/maildeck.mp4)

</div>

## Can you still read the showtime?

Watch the [source jump](docs/media/maildeck.mp4#t=17) at 0:17, the [simulated Claude Code repair](docs/media/maildeck.mp4#t=43) at 0:43, and the [retest in MailDeck](docs/media/maildeck.mp4#t=67) at 1:07. The terminal reenacts the workflow using local MCP results.

The [Signal newsletter](examples/signal.html) puts white lettering on a dark gradient. Remove that effect and the lettering lands on cream. MailDeck flags the table cell on line 8 and shows the failure beside the original layout. The [corrected email](examples/signal-fixed.html) uses a solid navy fill. The included browser test verifies the changed pixels and checks that both layouts now match.

| What you want to check | Where to look |
| --- | --- |
| Will the design survive losing an effect? | Compare the Gmail CSS subset with the New Outlook fallback and mobile widths. |
| What changed between two sends? | Import a second HTML or EML file and compare source, structure and pixels. |
| Which line needs an edit? | Select a finding to see the source, likely affected profiles and suggested fix. |
| What did a particular inbox display? | Import a screenshot or capture a client window. Switch to **Captures only** to review the evidence. |

**Know what the preview proves.** Automatic layouts run in local Chromium. The Outlook fallback deliberately removes effects. For client-specific sign-off, use a capture from that client. [How the profiles work](docs/guide.md#automatic-previews)

## Quick start

Install [Rust](https://rustup.rs/), the Visual Studio C++ build tools, and Edge or Chrome on Windows x64. The repository pins Rust 1.91.0.

```powershell
git clone https://github.com/dhia-eddine-mahdaoui/MailDeck.git
cd MailDeck
cargo build --release --locked
.\target\release\maildeck.exe .\examples\signal.html
```

1. Enable **Gmail web** and **New Outlook**. Look at the time below the orange headline.
2. Open **Issues** and select the gradient warning. Click **Open source**.
3. Edit the file in your editor or import `examples/signal-fixed.html`. Recheck the time and finding count.

For your own newsletter, drop in an HTML file or a saved email (`.eml`). No account or domain is required for local checks.

## Give your editor the same tests

Run `maildeck.exe --mcp` through a compatible client. [Set up Claude Code or another MCP host](docs/mcp.md) and try this prompt.

> Check examples/signal.html with MailDeck. Compare the event time in both desktop profiles, fix the contrast in a copy, and show me the two previews after the edit.

`inspect_email` returns line-level findings. `preview_email` returns actual PNGs from the local renderer. The editor controls file changes. The server accepts inline content and has no file-editing tool.

## Keep private sends private

- Local import and inspection work offline. **Show images** contacts remote hosts and can trigger tracking.
- The optional [Mail.tm](https://mail.tm/) inbox receives the entire message through a third party. Use synthetic test sends. [Inbox setup and deletion](docs/guide.md#receive-a-test-send)
- Your MCP host may share text and pixels with a model provider. Keep confidential material out of cloud sessions.
- Use synthetic data in issues and contributions. Review screenshots, exports and Git history before sharing.

[Edit the film](studio/README.md) · [Build and test](docs/guide.md#build-and-test) · [License and third-party notices](docs/notices.md)
