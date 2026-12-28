#!/usr/bin/env python3
"""Measure real drummers' fills and open hi-hats from the Groove MIDI Dataset
(GMD, Magenta / Google, CC BY 4.0): how often each one-beat rhythm turns up,
how fills move around the kit, where the kick goes, and how often the hats are
open. The numbers in src/hands.rs come from here; only statistics are used, no
phrases are copied.

    uv run --no-project --with numpy,mido python -I tools/gmd_fills.py path/to/groove
"""
import sys,csv,mido,numpy as np
from collections import Counter,defaultdict
from concurrent.futures import ProcessPoolExecutor
G=sys.argv[1]
K={35,36};SN={38,40,37};T={48:1,50:1,45:2,47:2,43:3,58:3,41:3};CY={49,55,57,52,51,59,53};HO={46,26};HC={42,22}
def load(p):
    m=mido.MidiFile(p);t=0;e=[]
    for x in mido.merge_tracks(m.tracks):
        t+=x.time
        if x.type=='note_on' and x.velocity>0:e.append((t/m.ticks_per_beat,x.note,x.velocity))
    return e
GR={'16':[0,6,12,18],'trip':[0,8,16],'32':[0,3,6,9,12,15,18,21],'sext':[0,4,8,12,16,20]}
def cell(ts):
    best=None
    for g,pen in(('16',0),('trip',.35),('32',.9),('sext',.9)):
        pts=GR[g]+[24]; r=[min(abs(t*24-p) for p in pts) for t in ts]; q=tuple(sorted({min(pts,key=lambda p:abs(t*24-p)) for t in ts}-{24}))
        lost=len(ts)-len(q)
        c=np.mean(r)+pen+lost*.6
        if best is None or c<best[0]: best=(c,g,q)
    return best[1:]
def job(r):
    e=load(G+'/'+r['midi_filename']); f=r['beat_type']=='fill'; st=r['style'].split('/')[0]
    if not f:
        o=np.zeros((2,16));
        for t,n,v in e:
            i=0 if n in HO else 1 if n in HC else None
            if i is not None:o[i][int(round(t*4))%16]+=1
        return('b',st,o)
    h=[(t,0 if n in SN else T[n],v) for t,n,v in e if n in SN or n in T]
    if len(h)<4:return None
    # merge flams/doubles closer than 35ms
    lim=.035*float(r['bpm'])/60; m=[];fl=0
    for x in h:
        if m and x[0]-m[-1][0]<lim:
            fl+=1
            if x[2]>m[-1][2]:m[-1]=(m[-1][0],x[1],x[2])
        else:m.append(x)
    beats=defaultdict(list)
    for x in m:beats[int(np.floor(x[0]+.08))].append(x)
    cells=[];nb=max(beats)-min(beats)+1
    for b,xs in beats.items(): cells.append(cell([max(0,x[0]-b) for x in xs]))
    tr=np.zeros((4,4))
    for a,b in zip(m,m[1:]):
        if b[0]-a[0]<=1.05:tr[a[1]][b[1]]+=1
    ks=[t for t,n,v in e if n in K]; withh=sum(any(abs(t-x[0])<lim for x in m) for t in ks)
    onb=sum(abs(t-round(t))<.1 for t in ks)
    vs=[x[2] for x in m]; mv=np.mean(vs)
    vel=defaultdict(list)
    for x in m: vel[int(round((x[0]%1)*4))%4].append(x[2]/mv)
    return('f',st,cells,tr,fl/len(h),len(ks),withh,onb,nb,len(m),{k:np.mean(v) for k,v in vel.items()},np.mean(np.array(vs)<55),float(r['bpm']),[x[1] for x in m][-1])
R=[r for r in csv.DictReader(open(G+'/info.csv')) if r['time_signature']=='4-4' and (r['beat_type']=='fill' or float(r['duration'])>20)]
with ProcessPoolExecutor(6) as ex:X=[x for x in ex.map(job,R,chunksize=16) if x]
F=[x for x in X if x[0]=='f'];print('fills',len(F),Counter(x[1] for x in F).most_common())
kinds=Counter(c[0] for x in F for c in x[2]);tot=sum(kinds.values());print({k:round(v/tot,3) for k,v in kinds.items()})
for lab,sel in(('slow<95',lambda b:b<95),('95-125',lambda b:95<=b<125),('fast',lambda b:b>=125)):
    c=Counter(c[0] for x in F if sel(x[12]) for c in x[2]);t=sum(c.values());print(lab,{k:round(v/t,2) for k,v in c.items()})
C=Counter(c for x in F for c in x[2]);print('cells',[(g,q,round(n/tot,3)) for (g,q),n in C.most_common(34)])
tr=sum(x[3] for x in F);print('transition S,H,M,F\n',(tr/tr.sum(1,keepdims=True)).round(2),(tr.sum(1)/tr.sum()).round(2))
print('flam share %.3f kicks/hit %.2f with-hand %.2f onbeat %.2f'%(np.mean([x[4] for x in F]),sum(x[5] for x in F)/sum(x[9] for x in F),sum(x[6] for x in F)/sum(x[5] for x in F),sum(x[7] for x in F)/sum(x[5] for x in F)))
print('vel by 16th',{k:round(float(np.mean([x[10][k] for x in F if k in x[10]])),2) for k in range(4)},'soft share %.2f'%np.mean([x[11] for x in F]))
print('last drum',Counter(x[13] for x in F))
B=defaultdict(lambda:np.zeros((2,16)))
for x in X:
    if x[0]=='b':B[x[1]]+=x[2];B['ALL']+=x[2]
for k,o in B.items():
    if o.sum()>1500:print(k,round(o[0].sum()/o.sum(),2),(o[0]/np.maximum(1,o.sum(0))).round(2).reshape(4,4).mean(0).round(2))
