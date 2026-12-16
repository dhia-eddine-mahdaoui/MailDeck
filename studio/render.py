"""Build the screen walkthrough from the repo root with rustc and FFmpeg."""
import os
import shutil
import subprocess as sp
import sys
from pathlib import Path

os.chdir(Path(__file__).resolve().parents[1])
work = Path("target/action")
work.mkdir(parents=True, exist_ok=True)
media = Path("docs/media")
media.mkdir(parents=True, exist_ok=True)
ff = (os.environ.get("FFMPEG") or shutil.which("ffmpeg")
      or next((str(p) for p in Path("target/media-tools").rglob("ffmpeg*.exe")), None))
if not ff:
    raise SystemExit("Install FFmpeg with libass or set FFMPEG to its path.")
os.environ["FFMPEG"] = ff
exe = work / ("direct.exe" if os.name == "nt" else "direct")
base = work / "base.mp4"
sp.run(["rustc","--edition","2021","-O","-C","target-cpu=native","studio/motion.rs","-o",str(exe)],check=True)
if "overlay" not in sys.argv:
    with sp.Popen([str(exe)],stdout=sp.PIPE) as process:
        sp.run([ff,"-v","error","-y","-f","rawvideo","-pix_fmt","rgba","-s","1920x1080","-r","48","-i","-",
                "-c:v","libx264","-preset","veryfast","-crf","13","-pix_fmt","yuv420p",str(base)],
               stdin=process.stdout,check=True)
        if process.wait():
            raise RuntimeError("Screen capture renderer failed")
sp.run([str(exe),"audio"],check=True)

ass = r"""[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
WrapStyle: 2
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Regular,Segoe UI,44,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
def ts(t):
    return "0:00:%05.2f"%t
def color(s):
    return s[4:]+s[2:4]+s[:2]
def event(a,b,tag,s,layer=1):
    global ass
    ass+=f"Dialogue: {layer},{ts(a)},{ts(b)},Regular,,0,0,0,,{{{tag}}}{s}\n"
white,grey,orange,green,red,blue="F5F4F1","A6AFBD","FF9364","85E4AE","FF9E95","95BDFF"
mono="Cascadia Mono"
sans="Segoe UI Semibold"
def txt(a,b,x,y,s,z=44,c=white,font=mono,fx=""):
    event(a,b,fr"\pos({x},{y})\fn{font}\fs{z}\1c&H{color(c)}&"+fx,s)
def box(a,b,x,y,w,h,c):
    event(a,b,fr"\pos({x},{y})\p1\1c&H{color(c)}&",f"m 0 0 l {w} 0 {w} {h} 0 {h}",0)

# Captions sit below the screen so that even the issue dock remains visible.
for a,b,label,caption in [
    (0,3.42,"MailDeck","The event time disappears in the Outlook fallback."),
    (3.42,6.58,"Issues","I open the issue list and select the gradient warning."),
    (6.58,9.32,"Inspector","The warning points to line 8. I click Open source."),
    (9.32,12.05,"Line 8","White text sits on a cream table cell."),
    (12.05,16,"Line 9","I search for the gradient that normally hides the cream."),
    (16,19.6,"Claude Code","I ask Claude to check the file through MailDeck MCP."),
    (19.6,24.85,"MCP","Claude checks the source and compares both previews."),
    (24.85,29.8,"Edit","Claude replaces the cream and gradient with solid navy."),
    (29.8,35.5,"Retest","The same checks run again on the corrected copy."),
    (35.5,39,"MailDeck","I reopen signal-fixed.html. The issue count is zero."),
    (39,43,"Verified","The time is visible in both local previews.")]:
    txt(a,b,161,978,label,45,orange,sans,r"\fad(80,70)")
    txt(a,b,505,978,caption,46,white,sans,r"\fad(80,70)")

# Terminal reenactment. The values are from the fixture runs, not a Claude transcript.
end=35.5
box(16,end,160,34,1600,900,"101216")
box(16,end,160,34,1600,95,"22252B")
txt(16,end,205,53,"Claude Code",50,orange,sans)
txt(16,end,524,64,"signal.html    /    MailDeck MCP",33,grey)
txt(16,end,1432,61,"Simulated session",34,white,sans)
box(16,end,197,158,1526,134,"23272F")
txt(16,end,220,177,">",42,orange)
def type_line(t,x,y,s):
    for i in range(len(s)):
        txt(t,t+0.031,x,y,s[:i]+"▏",40)
        t+=0.031
    txt(t,end,x,y,s,40)
    return t
t=type_line(16.23,264,177,"Use MailDeck to find why the showtime disappears.")
type_line(t,264,231,"Fix a copy, then retest both profiles.")
def tool(start,finish,until,y,s,detail):
    for j in range(round((finish-start)*10)):
        txt(start+j/10,min(finish,start+(j+1)/10),218,y,"/-\\|"[j%4],41,orange)
    txt(finish,until,218,y,"●",38,green)
    txt(start,until,271,y,s,40,white)
    txt(finish,until,317,y+54,detail,35,grey)
tool(19.33,19.92,24.85,335,"Read(examples/signal.html)","15 lines")
tool(20.18,20.94,24.85,478,"maildeck · inspect_email (MCP)","High    outlook-effects    line 8")
tool(21.37,22.04,24.85,621,"maildeck · preview_email (gmail_web)","White text over the dark gradient")
tool(22.63,23.39,24.85,764,"maildeck · preview_email (outlook_fallback)","White text over #faf7ef   /   almost invisible")
txt(24.85,29.8,219,336,"The time relies on a gradient. I’ll give the cell a solid fill.",39)
txt(25.45,29.8,219,431,"Write(examples/signal-fixed.html)",42,orange)
txt(25.45,29.8,219,504,"Table cell styles",34,grey)
before=Path("examples/signal.html").read_text().splitlines()
after=Path("examples/signal-fixed.html").read_text().splitlines()
def fill(row):
    return "background-color:"+row.split("background-color:")[1].split(";")[0]+";"
for i,(n,s) in enumerate([(8,fill(before[7])),(9,before[8].split('"')[0]),(8,fill(after[7]))]):
    a=25.88+i*0.69
    y=571+76*i
    box(a,29.8,209,y,1501,72,"382326" if i<2 else "163429")
    txt(a,29.8,233,y+12,f"{n}   {'-' if i<2 else '+'}  {s}",38,red if i<2 else green)
txt(28.33,29.8,219,826,"Saved a copy. The original is unchanged.",36,green)
tool(29.8,30.34,end,333,"maildeck · inspect_email (MCP)","signal-fixed.html    /    0 findings")
tool(30.79,31.52,end,474,"maildeck · preview_email (gmail_web)","Friday, 8 PM   /   Studio 04")
tool(31.86,32.58,end,615,"maildeck · preview_email (outlook_fallback)","Friday, 8 PM   /   Studio 04")
txt(32.93,end,219,790,"Both local previews now show the time on navy.",43,green)
txt(33.53,end,219,848,"Open signal-fixed.html in MailDeck to review.",36,grey)
(work/"walk.ass").write_text(ass,encoding="utf8")
sp.run([ff,"-v","error","-y","-i",str(base),"-f","f32le","-ar","48000","-ac","2","-i",str(work/"sound.raw"),
        "-vf","ass=target/action/walk.ass","-af","loudnorm=I=-16:TP=-1.5:LRA=10,aresample=48000",
        "-c:a","aac","-b:a","224k","-c:v","libx264","-preset","veryfast","-crf","16","-movflags","+faststart",
        str(media/"maildeck.mp4")],check=True)
sp.run([ff,"-v","error","-y","-i",str(media/"maildeck.mp4"),"-vf",
        "setpts=N/132/TB,fps=9,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=192[p];[b][p]paletteuse=dither=none:diff_mode=rectangle",
        "-loop","0",str(media/"maildeck.gif")],check=True)
