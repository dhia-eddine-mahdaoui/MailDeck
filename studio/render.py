"""Combine the full particle film with three UI inserts. Run from the repo root."""
import os
import shutil
import subprocess as sp
import sys
from pathlib import Path

os.chdir(Path(__file__).resolve().parents[1])
ff = (os.environ.get("FFMPEG") or shutil.which("ffmpeg")
      or next((str(p) for p in Path("target/media-tools").rglob("ffmpeg*.exe")), None))
if not ff:
    raise SystemExit("Install FFmpeg with libass and libx264, or set FFMPEG.")
os.environ["FFMPEG"] = ff
media = Path("docs/media")
media.mkdir(parents=True, exist_ok=True)
film = media / "maildeck.mp4"
particles = "target/motion/maildeck.mp4"
walkthrough = "target/action/maildeck.mp4"
fps = 48
overlap = 18
# Frame ranges are start-inclusive and end-exclusive. The four original
# intervals cover every frame of the particle master exactly once.
timeline = [
    (particles, 0, 826),
    (walkthrough, 164, 768),       # Issues > Open source > gradient search
    (particles, 826, 1445),
    (walkthrough, 768, 1704),      # Claude Code simulation, patch and tests
    (particles, 1445, 1651),
    (walkthrough, 1704, 2064),     # Reopened document and issue count
    (particles, 1651, 2064),
]

def assemble():
    args = [ff, "-hide_banner", "-loglevel", "error", "-y", "-filter_complex_threads", "4"]
    graph = []
    length = 0
    for i, (file, start, stop) in enumerate(timeline):
        count = stop-start
        args += ["-threads", "2", "-ss", str(start/fps), "-t", str(count/fps), "-i", file]
        graph.append(f"[{i}:v]trim=end_frame={count},settb=1/48,setpts=N,setsar=1,format=yuv420p[v{i}]")
        graph.append(f"[{i}:a]atrim=end_sample={count*1000},asetpts=PTS-STARTPTS[a{i}]")
        if i == 0:
            video, audio = "v0", "a0"
        else:
            length -= overlap
            graph.append(f"[{video}][v{i}]xfade=transition=fade:duration={overlap/fps}:offset={length/fps}[out{i}]")
            graph.append(f"[{audio}][a{i}]acrossfade=ns={overlap*1000}:c1=qsin:c2=qsin[mix{i}]")
            video, audio = f"out{i}", f"mix{i}"
        length += count
    print(f"Encoding {length} frames at {fps} fps", flush=True)
    sp.run(args + ["-filter_complex", ";".join(graph), "-map", f"[{video}]", "-map", f"[{audio}]",
        "-c:v", "libx264", "-threads", "6", "-preset", "veryfast", "-crf", "20",
        "-maxrate", "8100k", "-bufsize", "13000k", "-pix_fmt", "yuv420p",
        "-colorspace", "bt709", "-c:a", "aac", "-b:a", "224k",
        "-movflags", "+faststart", str(film)], check=True)

def teaser():
    # A short loop showing the envelope, code, source jump, prompt, edit and result.
    ranges = [(0.9,4.65),(13.6,16.8),(22.6,27.2),(39,41.8),(43.1,45.7),
              (48.7,51.4),(54.2,56.9),(65.5,68.2),(72.7,79.8)]
    keep = "+".join(f"between(t,{a},{b})" for a,b in ranges)
    filters = ("select='"+keep+"',setpts=N/108/TB,fps=10,scale=800:-1:flags=lanczos,"
        "format=rgb24,lutrgb=r='if(lt(val,19),7,val)':g='if(lt(val,19),7,val)':"
        "b='if(lt(val,26),9,val)',split[a][b];[a]palettegen=max_colors=160[p];"
        "[b][p]paletteuse=dither=none:diff_mode=rectangle")
    sp.run([ff, "-v", "error", "-y", "-i", str(film), "-vf", filters, "-loop", "0",
            str(media / "maildeck.gif")], check=True)

if __name__ == "__main__":
    if "gif" not in sys.argv:
        if "combine" not in sys.argv:
            for part in ["particles", "walkthrough"]:
                sp.run([sys.executable, f"studio/{part}/render.py"], check=True)
        assemble()
    teaser()
