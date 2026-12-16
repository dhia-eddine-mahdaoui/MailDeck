# Before you hit send

The editable 43-second MailDeck walkthrough uses real interface captures and local browser previews of the synthetic Signal email. The Claude prompt is an example. The reported checks and pixels came from the local MCP server.

## Make a cut

Install Rust 1.91, Python 3.11 or later, Pillow and an FFmpeg build with libx264 and AAC. Run from the directory containing the studio folder. Set `FFMPEG` to the executable path if it is outside PATH.

```powershell
python -m pip install Pillow
python studio/render.py proof 2.2 10.6 20.3 40.7
python studio/render.py
```

The first render downloads [Inter](https://fonts.google.com/specimen/Inter) and [Instrument Serif Italic](https://fonts.google.com/specimen/Instrument+Serif) from Google Fonts. Both use the SIL Open Font License. To work offline put the Inter variable TTF and Instrument Serif Italic TTF in `target/motion` as `Inter.ttf` and `Serif.ttf`. The app itself has no dependency on these tools or fonts.

The master is `target/motion/maildeck.mp4` at 1920 × 1080, 48 fps with 48 kHz stereo audio. The script also replaces the 720p video and looping GIF in `docs/media`. Allow at least 600 MB for output and intermediate files.

## What to edit

| File | Controls |
| --- | --- |
| `motion.rs` | 40,000 persistent particle identities, sampled shapes, camera projection, flight paths, screen placement and caption timing |
| `render.py` | Text, typefaces, colors, still proofs, encoding and GIF selection |
| `score.rs` | Chords, plucks, stereo sweeps, key clicks and reflections |
| `frames/` | MailDeck interface captures and the two local profile tests. Use synthetic images only. |

The ten sequences last 4.3 seconds each. Pass times in seconds after `proof` to inspect individual frames. Use `python studio/render.py mux` after a full render to rebuild the audio and web files from the cached silent movie. Text or camera changes need a full render.

The two original templates are [signal.html](../examples/signal.html) and [signal-fixed.html](../examples/signal-fixed.html). The preview panels show a deliberately stripped gradient in the Outlook fallback. Actual mail client behavior needs separate verification.
