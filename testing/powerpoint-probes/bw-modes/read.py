"""Reads the captures run.sh wrote into <out-dir> (python3 -I read.py <out-dir>) and prints, per
slide and mode, the colour of the fill, the line and the text, converted from the capture's display
profile to sRGB; slide 2 adds the gradient's right end, slide 3 the picture's four quadrants and
slide 5 the accent greys and the grey steps. The first row of the grid's third row lies below the
slide's bottom in the window, so only its fill and line are on the slide."""

import sys, json
from PIL import Image, ImageCms
import io
from collections import Counter
OUT=sys.argv[1]
def load(path):
    im=Image.open(path)
    src=ImageCms.ImageCmsProfile(io.BytesIO(im.info["icc_profile"]))
    return ImageCms.profileToProfile(im.convert("RGB"),src,ImageCms.createProfile("sRGB"),renderingIntent=1)
col=load(f"{OUT}/colour-1.png")
W,H=col.size
# find the orange cell 0: pixels close to ED7D31
xs=[];ys=[]
# The first cell, searched for where PowerPoint 16.114 shows it at 100 % in its window on this
# machine (a 1600 by 900 pt window, the thumbnails pane open).
for y in range(560,960,1):
    for x in range(1080,1500,1):
        r,g,b=col.getpixel((x,y))
        if abs(r-0xED)<12 and abs(g-0x7D)<12 and abs(b-0x31)<12:
            xs.append(x);ys.append(y)
x0,x1,y0,y1=min(xs),max(xs),min(ys),max(ys)
# the orange fill spans the cell less half the 6 pt line on each side
scale=(x1-x0)/(150-6)
ox=x0-(20+3)*scale; oy=y0-(20+3)*scale
modes=["clr","auto","gray","ltGray","invGray","grayWhite","blackGray","blackWhite","black","white","hidden","none"]
def P(img,x,y): return img.getpixel((int(ox+x*scale),int(oy+y*scale)))
def hexs(c): return "%02X%02X%02X"%c
out={}
for slide in (1,2,3,4):
    img=load(f"{OUT}/bw-{slide}.png")
    row={}
    for i,m in enumerate(modes):
        cx,cy=20+(i%4)*172,20+(i//4)*168
        fill=P(img,cx+12,cy+12)
        line=P(img,cx+0.2,cy+40)
        # text: the most common colour in the text box other than the fill
        c=Counter()
        for dy in range(-14,15,2):
            for dx in range(-24,25,2):
                p=P(img,cx+75+dx,cy+65+dy)
                if max(abs(p[k]-fill[k]) for k in range(3))>20: c[p]+=1
        text=c.most_common(1)[0][0] if c else None
        row[m]={"fill":hexs(fill),"line":hexs(line),"text":hexs(text) if text else None}
        if slide==2:
            row[m]["fill_right"]=hexs(P(img,cx+138,cy+12))
        if slide==3:
            row[m]["quads"]=[hexs(P(img,cx+30,cy+30)),hexs(P(img,cx+120,cy+30)),hexs(P(img,cx+30,cy+100)),hexs(P(img,cx+120,cy+100))]
    out[slide]=row
img=load(f"{OUT}/bw-5.png")
acc=[hexs(P(img,20+i*112+50,95)) for i in range(6)]
steps=[hexs(P(img,20+i*62+28,295)) for i in range(11)]
out[5]={"accent_gray":acc,"steps_blackWhite":steps}
# background slide 4 colour
out["bg4"]=hexs(P(load(f"{OUT}/bw-4.png"),10,10))
print(json.dumps(out,indent=0))
