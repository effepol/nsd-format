#!/usr/bin/env python3
"""Filo cucito in vista dove l'originale non ne ha, mm per file.

  vista.py <CLI> <dst2nsd> [<dst2nsd> ...]

Il banco B.6/B.7 guarda un oggetto alla volta e non vede i collegamenti né
l'ordine. 019 e 703 restano fuori (tempo, paillettes). Nei riempimenti radi ad
anelli (020, 022) gli anelli sfasati contano come filo in più.
"""
import glob
import os
import subprocess
import sys

import cv2
import numpy as np
import pyembroidery as pe

R=10 # px/mm
def img(f):
    p=pe.read(f); q=[(x/10,y/10,k&255) for x,y,k in p.stitches]; return q
def paint(q,o,sh,w):
    m=np.zeros(sh,np.uint8); 
    for a,b in zip(q,q[1:]):
        if b[2]==0 and a[2] in(0,): cv2.line(m,(int((a[0]-o[0])*R),int((a[1]-o[1])*R)),(int((b[0]-o[0])*R),int((b[1]-o[1])*R)),255,w)
    return m
CLI = sys.argv[1]
for b in sys.argv[2:]:
    T=0;W=[]
    for f in sorted(glob.glob(os.path.dirname(os.path.abspath(__file__)) + '/../../engine/tests/dst/*/disegno.dst')):
        n=os.path.basename(os.path.dirname(f))[:3]
        if n in('019','703'): continue
        subprocess.run([b,f,'-o','/tmp/v.nsd','--force'],capture_output=True); 
        if subprocess.run([CLI,'convert','/tmp/v.nsd','/tmp/v.dst'],capture_output=True).returncode: continue
        A,B=img(f),img('/tmp/v.dst'); P=[p for p in A+B]; o=(min(p[0] for p in P)-2,min(p[1] for p in P)-2); sh=(int((max(p[1] for p in P)-o[1]+2)*R),int((max(p[0] for p in P)-o[0]+2)*R))
        far=paint(B,o,sh,3)&~paint(A,o,sh,18)
        c=far.sum()/255/R/3; T+=c
        if c>1: W.append((n,round(c,1)))
    print(b,round(T,1),'mm',W)
