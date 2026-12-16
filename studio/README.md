# Before you hit send

The [extended film](../docs/media/maildeck.mp4) keeps the complete particle sequence. Three screen recordings built from UI test captures and a simulated terminal show how to investigate and fix the Signal newsletter.

| Time | Scene |
| --- | --- |
| 0:00 | The particle envelope opens the film. Compare the Gmail CSS subset and Outlook fallback. |
| 0:17 | Select the warning, open the highlighted cell on line 8 and search for the gradient on line 9. |
| 0:29 | Review the solid background fix and check the two previews. |
| 0:42 | A simulated Claude Code terminal inspects the original, writes a corrected copy and repeats both checks. |
| 1:05 | The fixed document opens in MailDeck with zero findings. |
| 1:12 | Compare the two fallback images and return to the particle logo. |

The terminal is a labeled reenactment based on local MailDeck MCP findings and previews. Actual client verification requires inbox captures. The two fixtures are [signal.html](../examples/signal.html) and [signal-fixed.html](../examples/signal-fixed.html).

## Rebuild the film

Use Windows with Rust 1.91, Python 3.11+, Pillow, FFmpeg with libass, libx264 and AAC, Segoe UI Semibold and Cascadia Mono. Run from the directory containing the studio folder. If needed, set ~FFMPEG~ to the full path of the encoder.

~~~powershell
python -m pip install Pillow
python studio/render.py
~~~

The first render downloads [Inter](https://fonts.google.com/specimen/Inter) and [Instrument Serif Italic](https://fonts.google.com/specimen/Instrument+Serif) from Google Fonts. Both use the SIL Open Font License. For offline rendering place the variable Inter TTF and Instrument Serif Italic TTF in ~target/motion~ as ~Inter.ttf~ and ~Serif.ttf~. Allow 1 GB of working space. These tools are only for editing the film.

The full script renders both 1080p sources and writes the combined 48 fps stereo video and looping GIF in ~docs/media~. Each stage can also run separately.

| Command | What it builds |
| --- | --- |
| ~python studio/particles/render.py~ | Particle master with 40,000 persistent points, camera, typography and score |
| ~python studio/walkthrough/render.py~ | MailDeck clicks, source search, simulated terminal and retest |
| ~python studio/render.py combine~ | Extended cut from the cached masters in ~target/motion~ and ~target/action~ |
| ~python studio/render.py gif~ | Short README loop from the finished film |

Edit the frame ranges in ~studio/render.py~ to change the insertion points. Each subfolder contains its own ~motion.rs~ for camera motion, ~score.rs~ for music and sound effects, and ~render.py~ for typography and encoding. The two sources share the synthetic captures under ~studio/frames~.

Run ~cargo test --locked --release live_browser_mcp_demo -- --ignored~ to check the fixture using local Chromium.
