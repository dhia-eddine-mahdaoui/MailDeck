# MailDeck walkthrough

The 43-second film follows a synthetic newsletter from the issue table through the source jump, gradient search, code edit and retest.

- **0–16 seconds** — Screens from a MailDeck UI test show the pointer route through Issues, the warning, Open source, and the search for `linear-gradient`. The cell starts on line 8 and its gradient is on line 9.
- **16–35.5 seconds** — The Claude Code terminal is a labeled simulation. The film uses the finding and local preview results from the Signal fixture. It does not record an authenticated Claude session. The before and after styles come directly from the example files.
- **35.5–43 seconds** — The corrected HTML is open in MailDeck. The two local profiles agree and the issue count is zero. Client-specific verification still needs actual inbox captures.

## Rebuild

Use Windows with Rust 1.91, Python 3.11+, FFmpeg with libass, libx264 and AAC, and the Segoe UI Semibold and Cascadia Mono fonts. Run from the directory containing the studio folder. Set `FFMPEG` to the executable path if FFmpeg is outside PATH.

```powershell
python studio/render.py
```

The script replaces the 1080p, 48 fps [video](../docs/media/maildeck.mp4) and [looping GIF](../docs/media/maildeck.gif). After the first render use `python studio/render.py overlay` to update the captions, terminal and sound without rerendering the pointer track.

| File | Edit here |
| --- | --- |
| `motion.rs` | Pointer positions, click indicators, captured frames, zoom and pan timing |
| `render.py` | Simulated terminal, typing, diff, timed subtitles, MP4 and GIF encoding |
| `score.rs` | Original stereo soundtrack, key taps and click cues |
| `frames/f00.png` through `f09.png` | MailDeck captures from the synthetic example |
| `frames/app3.png` | Final corrected document in MailDeck |

Compare [signal.html](../examples/signal.html) with [signal-fixed.html](../examples/signal-fixed.html). Run `cargo test --locked --release live_browser_mcp_demo -- --ignored` to check the fixture using local Chromium.
