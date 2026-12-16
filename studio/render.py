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
overlap = 30
# Master frame, walkthrough in/out (exclusive), still handles, sweep direction.
# Start on stationary UI frames, away from the caption fades and camera pans.
inserts = [(826, 193, 759, 56, 57, -1),
           (1445, 775, 1695, 34, 35, 1),
           (1651, 1710, 2064, 33, 34, -1)]
timeline = []
score_args = []
last = offset = 0
for cut, first, stop, head, tail, direction in inserts:
    timeline.append((particles, last, cut, 0, 0, direction))
    timeline.append((walkthrough, first, stop, head, tail, direction))
    # One frame is exactly 1000 stereo sample pairs. Share the same edit
    # decisions with the composer instead of joining independently mixed clips.
    score_args.extend([cut+offset, cut+offset-overlap+head-first])
    offset += stop-first+head+tail-2*overlap
    score_args.append(cut+offset)
    last = cut
timeline.append((particles, last, 2064, 0, 0, -1))
frames = 2064+offset

def assemble():
    exe = Path("target") / ("score.exe" if os.name=="nt" else "score")
    exe.parent.mkdir(exist_ok=True)
    sp.run(["rustc","--edition=2021","-O","studio/score.rs","-o",str(exe)],check=True)
    args = [ff, "-hide_banner", "-loglevel", "error", "-y", "-filter_complex_threads", "4"]
    graph = []
    length = 0
    for i, (file, start, stop, head, tail, direction) in enumerate(timeline):
        count = stop-start
        args += ["-threads", "2", "-ss", str(start/fps), "-t", str(count/fps), "-i", file]
        graph.append(f"[{i}:v]trim=end_frame={count},tpad=start_mode=clone:start={head}:stop_mode=clone:stop={tail},settb=1/48,setpts=N,setsar=1,format=yuv420p[v{i}]")
        if i == 0:
            video = "v0"
        else:
            length -= overlap
            # Follow the lateral motion of the original dust stream. A narrow
            # curved feather replaces the full-screen opacity blend.
            x = "X/W" if direction>0 else "(1-X/W)"
            mask = f"clip(((1-P)*(1-P)*(1+2*P)*1.24-{x}-0.24*(Y/H-0.5)*(Y/H-0.5)-0.06)/0.12,0,1)"
            expr = f"A+(B-A)*{mask}"
            graph.append(f"[{video}][v{i}]xfade=transition=custom:expr='{expr}':duration={overlap/fps}:offset={length/fps}[out{i}]")
            video = f"out{i}"
        length += count+head+tail
    assert length == frames
    print(f"Encoding {length} frames at {fps} fps", flush=True)
    args += ["-f","f32le","-ar","48000","-ac","2","-i","pipe:0",
        "-filter_complex", ";".join(graph), "-map", f"[{video}]", "-map", f"{len(timeline)}:a",
        "-c:v", "libx264", "-threads", "6", "-preset", "veryfast", "-crf", "20",
        "-maxrate", "7600k", "-bufsize", "13000k", "-pix_fmt", "yuv420p",
        "-colorspace", "bt709", "-c:a", "aac", "-b:a", "224k",
        "-movflags", "+faststart", str(film)]
    with sp.Popen([str(exe),str(length),*map(str,score_args)],stdout=sp.PIPE) as music:
        sp.run(args,stdin=music.stdout,check=True)
        if music.wait():
            raise RuntimeError("Score rendering failed")

def teaser():
    # A short loop showing the envelope, code, source jump, prompt, edit and result.
    ranges = [(0.9,4.65),(13.6,16.8),(23.4,28.1),(40,42.8),(43.1,46.1),
              (49.4,52.1),(54.9,57.8),(67.3,70.7),(74.9,82.4)]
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
