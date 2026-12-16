"""Run from the repository root with Python 3, Pillow, rustc and FFmpeg."""
import os, sys, subprocess as sp, shutil, urllib.request
from pathlib import Path
from PIL import Image, ImageFont, ImageDraw

root = Path(__file__).resolve().parents[1]
os.chdir(root)
Path('docs/media').mkdir(exist_ok=True,parents=True)
work = Path('target/motion')
work.mkdir(exist_ok=True, parents=True)
ff = os.environ.get("FFMPEG") or shutil.which('ffmpeg') or next((str(p) for p in Path('target/media-tools').rglob('ffmpeg*.exe')), None)
if not ff: raise SystemExit('Install FFmpeg or set FFMPEG to its path.')
for name,url in [('Inter','inter/Inter%5Bopsz,wght%5D.ttf'),('Serif','instrumentserif/InstrumentSerif-Italic.ttf')]:
    path=work/(name+'.ttf')
    if not path.exists():
        urllib.request.urlretrieve('https://raw.githubusercontent.com/google/fonts/main/ofl/'+url,path)

# Typeset at twice output resolution. All source text remains editable here.
white='#F6F3EF'
blue='#739aff'
soft='#a4a7b3'
def line(name,*parts):
    layout=[]
    width=0
    for s,size,face,color in parts:
        f=ImageFont.truetype(str(work/(face+'.ttf')),2*size)
        if face=='Inter': f.set_variation_by_axes([24,500])
        track= -0.032*size*2 if face=='Inter' else -0.012*size*2
        for i,c in enumerate(s):
            layout.append((width,c,f,color))
            width+=f.getlength(s[i:i+2])-f.getlength(s[i+1:i+2])+track
    h=max(p[1] for p in parts)
    im=Image.new('RGBA',(int(width+60),int(h*3.3)))
    d=ImageDraw.Draw(im)
    for x,c,f,color in layout:d.text((x+24,h*2.25),c,font=f,fill=color,anchor='ls')
    # Premultiplied glyphs for subpixel compositing.
    im=im.convert('RGBa')
    (work/name).write_bytes(('%d %d\n'%im.size).encode()+im.tobytes())
def title(i,a,b,size=80):
    line('t'+str(i),(a,size,'Inter',white),(b,int(size*1.16),'Serif',white))
def small(name,s,size=39,c=white):line(name,(s,size,'Inter',c))
title(0,'Before you hit ','send.',102)
title(1,'One email. Two ','previews.',74)
title(2,'Where did the time ','go?',84)
title(3,'The clue is on ','line 8.',93)
title(4,'Give the text a ','solid background.',73)
title(5,'Reopen. ','Check again.',75)
title(6,'Ask Claude via ','MailDeck MCP.',81)
title(7,'Run the same checks ','twice.',75)
title(8,'Same time. Now ','readable.',83)
small('t9','MailDeck',134)
for k,s in enumerate(['Gmail CSS subset','Outlook fallback','Before','After']):
    small('label'+str(k),s,42)
small('reason','The gradient drops out. White text lands on cream.',43,soft)
small('filename','signal.html     /     line 8',39,blue)
small('ink','color: #ffffff;',64)
small('old','background-color: #faf7ef;',65)
small('css','background-image: linear-gradient(90deg, #191631, #403073);',48,soft)
line('new',('background-color: ',71,'Inter',white),('#191631;',71,'Inter',blue))
small('fix','0 findings     /     Both desktop layouts match',38,blue)
small('prompt','Example prompt',36,blue)
line('ask',('“Find the contrast bug.',65,'Inter',white))
line('ask2',('Fix the HTML and retest.”',65,'Inter',white))
small('tools','Local MCP run',38,blue)
small('tool1','inspect_email',49,soft)
small('tool2','preview_email',49,soft)
small('res1','1 finding on line 8',49)
small('res2','Gradient lost in fallback',49)
small('res3','0 findings after edit',49,blue)
small('res4','Time visible in both tests',49,blue)
small('sub','Newsletter QA for Windows',42,soft)
for f in Path('studio/frames').glob('*.png'):
    w,h=Image.open(f).size
    data=sp.check_output([ff,'-loglevel','error','-i',str(f),'-f','rawvideo','-pix_fmt','rgba','-'])
    (work/f.stem).write_bytes(('%d %d\n'%(w,h)).encode()+data)
exe=work/('motion.exe' if os.name=='nt' else 'motion')
sp.run(['rustc','--edition=2021','-O','-C','target-cpu=native','studio/motion.rs','-o',str(exe)],check=True)
if 'proof' in sys.argv:
    times=sys.argv[2:] or [str(2.15+i*4.3) for i in range(10)]
    for i,t in enumerate(times):
        data=sp.check_output([str(exe),t])
        sp.run([ff,'-v','error','-y','-f','rawvideo','-pix_fmt','rgba','-s','1920x1080','-i','-','-vf','scale=960:540','-frames:v','1',str(work/('preview%d.png'%i))],input=data,check=True)
    sys.exit()
if 'silent' not in sys.argv:sp.run([str(exe),'audio'],check=True)
output=work/'visuals.mp4'
if 'mux' not in sys.argv:
    with sp.Popen([str(exe)],stdout=sp.PIPE) as process:
        sp.run([ff,'-y','-loglevel','error','-f','rawvideo','-pix_fmt','rgba','-s','1920x1080','-r','48','-i','-',
            '-an',
            '-vf','scale=out_color_matrix=bt709,format=yuv420p','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709',
            '-c:v','libx264','-threads','6','-preset','veryfast','-crf','17','-movflags','+faststart',str(output)],
            stdin=process.stdout,check=True)
        if process.wait():raise RuntimeError('Renderer failed')
if 'silent' in sys.argv:sys.exit()
sp.run([ff,'-y','-v','error','-i',str(output),'-f','f32le','-ar','48000','-ac','2','-i',str(work/'sound.raw'),
        '-af','loudnorm=I=-16:TP=-1.5:LRA=10,aresample=48000','-c:a','aac','-b:a','256k',
        '-c:v','copy','-movflags','+faststart',str(work/'maildeck.mp4')],check=True)
output=work/'maildeck.mp4'
sp.run([ff,'-v','error','-y','-i',str(output),'-vf',
    "select='between(t,0.85,12.4)+between(t,18.0,24.9)+between(t,36.0,42.0)',setpts=N/108/TB,fps=10,scale=720:-1:flags=lanczos,format=rgb24,lutrgb=r='if(lt(val,21),7,val)':g='if(lt(val,21),7,val)':b='if(lt(val,29),9,val)',split[a][b];[a]palettegen=max_colors=112[p];[b][p]paletteuse=dither=none:diff_mode=rectangle",
    '-loop','0',str(work/'maildeck.gif')],check=True)
shutil.copy2(work/'maildeck.gif','docs/media')
sp.run([ff,'-y','-v','error','-i',str(output),'-vf','scale=1280:720:flags=lanczos',
        '-c:v','libx264','-preset','fast','-crf','22','-maxrate','3650k','-bufsize','6500k',
        '-c:a','copy','-movflags','+faststart','docs/media/maildeck.mp4'],check=True)
