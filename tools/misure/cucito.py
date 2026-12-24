#!/usr/bin/env python3
"""Originale e ricucito, uno accanto all'altro, con il filo alla sua larghezza.

  cucito.py <CLI> <dst2nsd> <cartella di uscita> 604 605 ...

I colori sono inventati: il DST non li contiene.
"""
import glob
import math
import os
import subprocess
import sys

import cairocffi as C
import pyembroidery as pe

CLI, MOTORE, USCITA = sys.argv[1:4]
DST = os.path.dirname(os.path.abspath(__file__)) + '/../../engine/tests/dst'
COL=[(.12,.30,.60),(.78,.16,.16),(.93,.70,.13),(.13,.50,.28),(.45,.20,.55),(.90,.45,.12),(.20,.60,.65),(.35,.22,.14),(.55,.55,.58)]
def read(f):
    p=pe.read(f); out=[];c=0;cut=0;cur=[];jump=False;last=None
    for x,y,k in p.stitches:
        k&=0xff
        if k==pe.STITCH:
            if jump: cur=[];out.append((c,cur));jump=False
            if not cur and not out: out.append((c,cur))
            cur.append((x/10,y/10))
        elif k in(pe.COLOR_CHANGE,): c+=1;jump=True
        elif k in(pe.JUMP,pe.TRIM,pe.STOP): jump=True
    return [(c,s) for c,s in out if len(s)>1],sum(len(s) for _,s in out)
def bb(s):
    P=[p for _,q in s for p in q]; return min(p[0] for p in P),min(p[1] for p in P),max(p[0] for p in P),max(p[1] for p in P)
def draw(cx,segs,ox,oy,S,b):
    cx.save();cx.translate(ox-b[0]*S,oy-b[1]*S);cx.scale(S,S);cx.set_line_cap(C.LINE_CAP_ROUND)
    for c,s in segs:
        r,g,l=COL[c%len(COL)]
        for a,q in zip(s,s[1:]):
            d=math.dist(a,q)
            if d<.01: continue
            t=.75+.35*abs((q[0]-a[0])/d)     # la luce cambia con la direzione
            for w,k in((.42,.62*t),(.30,1.0*t),(.10,1.35*t)):
                cx.set_source_rgb(min(1,r*k),min(1,g*k),min(1,l*k)); cx.set_line_width(w); cx.move_to(*a);cx.line_to(*q);cx.stroke()
    cx.restore()
for n in sys.argv[4:]:
    f=glob.glob(f'{DST}/{n}*/disegno.dst')[0]; o=f'{USCITA}/{n}'
    subprocess.run([MOTORE,f,'-o',o+'.nsd','--force'],check=True,capture_output=True)
    subprocess.run([CLI,'convert',o+'.nsd',o+'-ricucito.dst'],check=True,capture_output=True)
    (A,na),(B,nb)=read(f),read(o+'-ricucito.dst'); a,b=bb(A),bb(B)
    w=max(a[2]-a[0],b[2]-b[0])+4;h=max(a[3]-a[1],b[3]-b[1])+4
    S=min(40,2000/w,2000/h); W=int(w*S);H=int(h*S);T=90; V=w>=h*0.9
    sf=C.ImageSurface(C.FORMAT_RGB24,W if V else 2*W,2*(H+T) if V else H+T); cx=C.Context(sf);cx.set_source_rgb(.97,.97,.95);cx.paint()
    for i,(s,k,t,m) in enumerate(((A,a,'originale',na),(B,b,'ricucito dal motore',nb))):
        x,y=(0,i*(H+T)) if V else (i*W,0)
        cx.set_source_rgb(.1,.1,.1);cx.select_font_face('DejaVu Sans',C.FONT_SLANT_NORMAL,C.FONT_WEIGHT_BOLD);cx.set_font_size(min(46,W/22));cx.move_to(x+24,y+60);cx.show_text(f'{n}  {t}   {m} punti')
        draw(cx,s,x+2*S,y+T+2*S,S,k)
    sf.write_to_png(o+'.png'); print(n,sf.get_width(),sf.get_height(),round(S,1),'px/mm',[round(v,1) for v in a],[round(v,1) for v in b])
