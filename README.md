<h1 align="center">
  <img src="docs/media/header.svg" width="100%" alt="MailDeck · Newsletter QA for Windows">
</h1>

<p align="center">
  <strong>Compare newsletter previews, jump to the offending HTML, and check the fix before you send.</strong>
</p>

<p align="center">
  <a href="https://github.com/dhia-eddine-mahdaoui/MailDeck/releases/latest"><strong>Download for Windows x64</strong></a> &nbsp; · &nbsp;
  <a href="#quick-start">Quick start</a> &nbsp; · &nbsp;
  <a href="#follow-the-bug">Walkthrough</a> &nbsp; · &nbsp;
  <a href="docs/mcp.md">Claude Code &amp; MCP</a> &nbsp; · &nbsp;
  <a href="docs/guide.md">User guide</a> &nbsp; · &nbsp;
  <a href="LICENSE">MIT license</a>
</p>

<p align="center">
  <a href="https://raw.githubusercontent.com/dhia-eddine-mahdaoui/MailDeck/main/docs/media/maildeck.mp4">
    <img src="docs/media/maildeck.gif" width="800" alt="MailDeck follows a contrast warning to line 8, shows a simulated Claude Code repair, and rechecks the corrected email.">
  </a>
  <br>
  <a href="https://raw.githubusercontent.com/dhia-eddine-mahdaoui/MailDeck/main/docs/media/maildeck.mp4"><strong>↓ Download the walkthrough with sound</strong></a>
  &nbsp; · &nbsp; MP4 &nbsp; · &nbsp; 1:23 &nbsp; · &nbsp; 1080p &nbsp; · &nbsp; 46 MB
</p>

## Follow the bug

**Can you read the showtime on the left?** Both panels below use the same Outlook fallback test. The only change is the background behind the white text.

| Before · 1 finding | After · 0 findings |
| :---: | :---: |
| [![White event time nearly disappears on cream](studio/frames/outlook_fallback0.png)](examples/signal.html#L8-L10) | [![Friday, 8 PM at Studio 04 is legible on solid navy](studio/frames/outlook_fallback1.png)](examples/signal-fixed.html#L8-L9) |
| [Inspect the original](examples/signal.html#L8-L10) | [See the corrected HTML](examples/signal-fixed.html#L8-L9) |

The Signal newsletter relies on a gradient to keep the event time readable. When the gradient drops out, the cream table cell shows through. MailDeck flags the opening tag on **line 8**. The gradient is on **line 9**.

```diff
- background-color: #faf7ef;
- background-image: linear-gradient(90deg, #191631, #403073);
+ background-color: #191631;
```

**In the video** &nbsp; 0:17 · Find the line &nbsp; / &nbsp; 0:43 · Repair with Claude Code &nbsp; / &nbsp; 1:07 · Retest

The simulated Claude Code session uses real MailDeck findings and local previews.

> [!IMPORTANT]
> Automatic previews use local Chromium. The Outlook fallback deliberately removes effects to reveal fragile designs. For proof of what an inbox displayed, [capture the actual client](docs/guide.md#real-client-captures).

## Quick start

MailDeck is a native Rust app for **Windows x64**. Local inspection works without an account, API key or domain.

[Download the Windows x64 ZIP](https://github.com/dhia-eddine-mahdaoui/MailDeck/releases/latest), extract it and open `maildeck.exe`. Drop `examples/signal.html` into the window to try the steps below. Automatic previews require Edge or Chrome. The portable build is unsigned.

Or install it with [Scoop](https://scoop.sh):

```powershell
scoop bucket add dhia https://github.com/dhia-eddine-mahdaoui/scoop-bucket
scoop install dhia/maildeck
```

<details>
<summary>Build from source</summary>

Install [Git](https://git-scm.com/download/win), [Rust via rustup](https://rustup.rs/) and the [Visual Studio C++ build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/). Use Edge or Chrome for automatic previews. The repo pins Rust 1.91.0.

```powershell
git clone https://github.com/dhia-eddine-mahdaoui/MailDeck.git
cd MailDeck
cargo build --release --locked
.\target\release\maildeck.exe .\examples\signal.html
```

</details>

1. **Compare.** Select **Gmail web** and **New Outlook**. Look beneath the orange headline.
2. **Inspect.** Click **Issues** → **Outlook may lose a gradient or shadow** → **Open source**.
3. **Retest.** Open `examples/signal-fixed.html` and check that the time is readable in both panes.

Ready for your own test? Drop a UTF-8 HTML file or a saved `.eml` onto the window. Use **Import** to add a second version.

## Choose your check

| Question | How to check it |
| --- | --- |
| Does the layout hold up on a phone? | Compare the 640 px desktop panes with the 360 px and 390 px [mobile layouts](docs/guide.md#automatic-previews). |
| Did the email change in transit? | [Receive a test send](docs/guide.md#receive-a-test-send) or import two saved messages. Compare decoded HTML, structure and pixels. |
| What happens with images blocked? | Start offline with embedded or attached artwork. Enable **Show images** for that message to compare. |
| Did a specific client render it correctly? | Import screenshots or capture client windows. Switch to **Captures only** and inspect pixel differences. |
| What should I share with a teammate? | Export an HTML or JSON report with rule IDs, source lines, suggested fixes and evidence hashes. |

## Use MailDeck from your editor

The same executable runs a local [Model Context Protocol server](docs/mcp.md). With Claude Code, register the installed app. If you used Scoop:

```powershell
claude mcp add --transport stdio --scope user maildeck -- "$(scoop prefix maildeck)\maildeck.exe" --mcp
```

If you downloaded the ZIP, use the full path to your `maildeck.exe` instead. From a source build, run this in the repository root:

```powershell
$exe = (Resolve-Path .\target\release\maildeck.exe).Path
claude mcp add --transport stdio --scope local maildeck -- "$exe" --mcp
claude mcp list
```

In Claude Desktop and other apps that install MCP bundles, download `maildeck-….mcpb` from the [latest release](https://github.com/dhia-eddine-mahdaoui/MailDeck/releases/latest) and open it. MailDeck is listed in the [official MCP Registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.dhia-eddine-mahdaoui/maildeck) as `io.github.dhia-eddine-mahdaoui/maildeck`.

Try this on the included fixture.

> Check examples/signal.html with MailDeck. Compare the event time in gmail_web and outlook_fallback. Fix the contrast in a copy, then rerun both checks and show me the results.

`inspect_email` returns findings and source lines. `preview_email` returns PNGs from the local renderer. The editor reads and writes files under its own permissions. [Other MCP clients and tool arguments →](docs/mcp.md)

## What leaves your computer?

Local import and inspection work offline by default. You choose when to connect.

- **Show images** contacts image hosts and can trigger tracking.
- **Temporary inbox** sends test mail through [Mail.tm](https://mail.tm/), which receives the full message. Use synthetic data and [delete the inbox](docs/guide.md#receive-a-test-send) after testing.
- **MCP** runs locally. A cloud-connected client may send the supplied HTML and rendered pixels to its model provider.

<details>
<summary><strong>Developer checks and contributions</strong></summary>

Run the Rust suite and the local browser regression from PowerShell.

```powershell
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo test --locked --release live_browser -- --ignored --test-threads=1
```

The Signal regression checks the affected pixels before and after the edit. When reporting a rendering issue, include a minimal synthetic example, the profile, viewport width, and expected result. Remove personal messages, tracking URLs and account details from screenshots.

[Build notes](docs/guide.md#build-and-test) · [Edit the walkthrough](studio/README.md) · [Third-party notices](docs/notices.md)

</details>

<p align="center">
  <br>
  <a href="docs/guide.md#session-and-controls">Keyboard shortcuts</a> &nbsp; · &nbsp;
  <a href="docs/guide.md#limits-of-the-evidence">Preview limits</a> &nbsp; · &nbsp;
  <a href="LICENSE">MIT</a>
</p>
