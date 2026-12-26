# Музыка финальной сцены: python tools/music/finale.py папка
from orch import *
CS=Inst('Strings/Cello Section/spic/*_v2_RR*.wav',gain=.62,rel=.18,pan=.25)
KS=Inst('Strings/Solo Contrabass/Spic/*_rr1.wav',gain=.6,rel=.2,pan=.15)
AS=Inst('Strings/Viola Section/spic/*.wav',gain=.42,rel=.15,pan=.05)
VT=Inst('Strings/Violin Section/Trem/*_v1.wav',gain=.32,sus=True,rel=.5,att=.25,pan=-.3)
VN=Inst('Strings/Violin Section/susVib/*_v2.wav',gain=.78,sus=True,rel=.4,att=.06,pan=-.3)
VA=Inst('Strings/Viola Section/susvib/*_v2_1.wav',gain=.42,sus=True,rel=.4,att=.08,pan=.05)
VC=Inst('Strings/Cello Section/susvib/*_v3_1.wav',gain=.55,sus=True,rel=.4,att=.06,pan=.25)
HN=Inst('Brass/F Horn/sus/*_v[13]_1.wav',gain=.9,sus=True,rel=.35,att=.03,pan=-.12)
TB=Inst('Brass/Tenor Trombone/sus/*_v3_1.wav',gain=.40,sus=True,rel=.3,att=.02,pan=.2)
TU=Inst('Brass/Tuba/sus/*_v3*.wav',gain=.42,sus=True,rel=.3,att=.03,pan=.1)
P=Inst('Keys/Upright Piano/Player_dyn1*',gain=1.5,rel=1.2,pan=-.1)
TP=Inst('Percussion/Timpani/*_v4_rr*.wav',gain=1,rel=.8,pan=.1) if 0 else None
import glob
B='VSCO 1 Percussion/drums/bass/'; have=lambda *a:[x for x in a if os.path.exists(V+x)]
BD=Shot(*have(B+'bdrum_ff_1.wav',B+'bdrum_fff_1.wav',B+'bdrum_fff_2.wav',B+'bdrum_f_1.wav'),gain=1.25)
BM=Shot(*have(B+'bdrum_mp_1.wav',B+'bdrum_mp_2.wav',B+'bdrum_p_1.wav'),gain=.8)
RL=Shot(*have(B+'bdrum_roll_long1.wav'),gain=1.0)
CY=Shot('VSCO 1 Percussion/varMetal/Cymbals/susp/susp_hit_softmall_roll2_cresc.wav',gain=.75)
GG=Shot('VSCO 1 Percussion/varMetal/Gong/gong_hit_f.wav',gain=.9); GP=Shot('VSCO 1 Percussion/varMetal/Gong/gong_hit_pp.wav',gain=.6)
tim={k:[os.path.relpath(p,V).replace('\\','/') for p in sorted(glob.glob(V+f'Percussion/Timpani/Timpani{k}_Hit_v*_rr*'))] for k in range(1,6)}
pit={1:41.48,2:46.75,3:49.53,4:52.52,5:54.63}   # измерено по первой моде кожи
N=dict(C=0,D=2,E=4,F=5,G=7,A=9,B=11)
def m(s):
    a=N[s[0]]; i=1
    if s[1] in '#b': a+=1 if s[1]=='#' else -1; i=2
    return a+12*(int(s[i:])+1)
# Пьеса в 46 тактов сочинена целиком, а сцене нужны 35 и планы, которые меняются на своих тактах (src/film.rs).
# Поэтому куски пьесы ложатся на такты сцены: (такт пьесы, сколько, такт сцены).
CUT=[(17,11,0),(36,2,11),(38,4,13),(28,2,22),(30,4,24),(38,7,28)]
# Файлы: до двери, план с оставшимися, от двери до конца. Каждый начинается на свою долю, хвосты перекрываются.
PARTS=dict(finale0=(0,13),finale1=(100,104),finale2=(13,35))
class Film:
    def __init__(s): s.m={k:Mix((v[1]-v[0])*4*b+6) for k,v in PARTS.items()}
    def put(s,inst,t,*a,**k):
        bar=int((t+.12)/(4*b))
        for n,(p,q) in PARTS.items():
            if p<=bar<q: s.m[n].add(inst,t-p*4*b,*a,**k)
    def add(s,inst,t,*a,**k):
        bar=int((t+.12)/(4*b))
        for p,n,to in CUT:
            if p<=bar<p+n: s.put(inst,t+(to-p)*4*b,*a,**k)
bpm=126; b=60/bpm; bars=46; M=Film(); at=lambda bar,beat=0:(bar*4+beat)*b
# Литавры: ближайшая бочка, подстроенная под ноту
TI=Inst.__new__(Inst); TI.gain,TI.sus,TI.pan,TI.rel,TI.att=1.0,False,.12,.6,0; TI.map={}; TI.cache={}; TI.rr=0
for k,v in tim.items():
    for p in v[-2:]: TI.map.setdefault(round(pit[k]),[]).append((V+p,pit[k]))
C={'Dm':('D2','A3 D4 F4'),'Bb':('Bb1','Bb3 D4 F4'),'Gm':('G1','G3 Bb3 D4'),'A':('A1','A3 C#4 E4'),'F':('F2','A3 C4 F4'),'C':('C2','G3 C4 E4'),'Eb':('Eb2','G3 Bb3 Eb4'),'D':('D2','A3 D4 F#4'),'G':('G1','G3 B3 D4'),'A4':('A1','A3 D4 E4')}
prog=('Dm Dm Dm Dm  Dm Dm Bb Bb Gm Gm A4 A  Dm C Bb F Gm Dm Eb A  Dm Bb F C Gm Bb A4 A  Dm Dm  Bb C D D Bb C D D  G D Bb D D D D D').split()
# Остинато: восьмые 3+3+2, во второй половине шестнадцатые у альтов
def osti(i,v,full):
    bass,mid=C[prog[i]]; r=m(bass); q=[m(x) for x in mid.split()]; r3=r+12
    fig=[0,7,12,0,7,12,0,12]
    for e in range(8):
        a=1.0 if e in(0,3,6) else .6; M.add(CS,at(i,e/2),r3+(fig[e] if fig[e]<8 else 12),.22,v*a,.22,.006)
        if e in(0,3,6): M.add(KS,at(i,e/2),r+(12 if r<33 else 0),.3,v*a*.9,.2,.006)
    if full:
        for s in range(16): M.add(AS,at(i,s/4),q[(s*2)%3] if s%4 else q[2],.14,v*full*(1 if s%4==0 else .55),.25,.005)
for i in range(38):
    if i in(28,29): continue
    osti(i,np.interp(i,[0,3,4,12,20,27,30,37],[.35,.6,.75,.9,1.1,1.2,1.1,1.0]),0 if i<12 else (.7 if i<20 else .9))
# Барабаны
def drum(i,v,big):
    r=m(C[prog[i]][0]); r=r+12 if r<36 else r
    for bt,a in ((0,1),(1.5,.7),(3,.85)):
        M.add(TI,at(i,bt),r,1.6,v*a*2.2,.35,.006); M.add(BD if big else BM,at(i,bt),0,1.8,v*a,.3,.006)
    if big and i%4==3:
        for k in range(4): M.add(TI,at(i,3+k/4),r,.6,v*(.8+.25*k),.35,.004)
for i in range(4,38):
    if i not in(28,29): drum(i,np.interp(i,[4,12,20,27,37],[.45,.65,.95,1.05,1.0]),i>=12)
M.add(RL,at(1),0,3*4*b,.45,.4); M.add(CY,at(10,2),0,6*b+2,.5,.5); M.add(CY,at(18,2),0,6*b+2,.7,.5); M.add(RL,at(28,1),0,7*b,.9,.4); M.add(CY,at(28,2),0,6*b+2.5,.9,.5)
for i in(12,20,30): M.add(GG,at(i),0,7,.6,.4)
M.add(GG,at(28),0,8,.8,.5)
# Дрожащие скрипки в начале
for i in range(0,12): M.add(VT,at(i),m('A4') if i%4<2 else m('Bb4'),4*b+.2,np.interp(i,[0,11],[.35,.9]),.5)
# Тема у валторн, вдвое медленнее, чем в меню
def line(I,seq,v,send=.45,shift=0):
    for bar,bt,p,d in seq: M.add(I,at(bar,bt),m(p)+shift,d*b+.08,v,send,.008)
th=[(4,0,'A3',3),(4,3,'F3',1),(5,0,'E3',2),(5,2,'D3',2),(6,0,'F3',3),(6,3,'D3',1),(7,0,'C3',2),(7,2,'D3',2),(8,0,'Bb3',3),(8,3,'G3',1),(9,0,'F3',2),(9,2,'D3',2),(10,0,'E3',4),(11,0,'C#3',2),(11,2,'E3',2)]
line(HN,th,.85)
th2=[(12,0,'A3',3),(12,3,'D4',1),(13,0,'C4',2),(13,2,'G3',2),(14,0,'Bb3',3),(14,3,'D4',1),(15,0,'C4',4),(16,0,'D4',3),(16,3,'Bb3',1),(17,0,'A3',2),(17,2,'F3',2),(18,0,'G3',2),(18,2,'Bb3',2),(19,0,'A3',2),(19,2,'C#4',2)]
line(HN,th2,1.0); line(VC,th2,.75)
th3=[(20,0,'A4',3),(20,3,'F4',1),(21,0,'D5',3),(21,3,'C5',1),(22,0,'A4',2),(22,2,'C5',2),(23,0,'G4',3),(23,3,'E4',1),(24,0,'Bb4',2),(24,2,'D5',2),(25,0,'F5',3),(25,3,'D5',1),(26,0,'E5',4),(27,0,'C#5',4)]
line(VN,th3,1.0); line(HN,th3,1.0,shift=-12); line(VA,th3,.8,shift=0)
for i in range(12,38):
    if i in(28,29): continue
    bass,mid=C[prog[i]]; q=[m(x) for x in mid.split()]; v=np.interp(i,[12,20,27,30,37],[.35,.7,.85,.95,.9])
    for p in q: M.add(TB,at(i),p-12 if p>57 else p-12+0,4*b,v*.7,.4)
    r=m(bass); M.add(TU,at(i),r if r>=33 else r,4*b,v,.35)
# Обрыв и взлёт: тот же мотив в мажоре
M.add(VT,at(28),m('A4'),8*b,.9,.6); M.add(VT,at(28),m('E5'),8*b,.6,.6); M.add(P,at(28,2),m('A4'),3,.9,.7); M.add(P,at(29),m('F4'),3,.8,.7); M.add(P,at(29,2),m('E4'),3,.8,.7)
up=[(30,0,'D5',3),(30,3,'F5',1),(31,0,'E5',2),(31,2,'G5',2),(32,0,'F#5',3),(32,3,'E5',1),(33,0,'D5',4),(34,0,'D5',2),(34,2,'F5',2),(35,0,'G5',3),(35,3,'E5',1),(36,0,'A5',4),(37,0,'F#5',4)]
line(VN,up,1.1); line(HN,up,1.05,shift=-12); line(VA,up,.85,shift=-12); line(VC,up,.7,shift=-24)
# Город остался внизу
for i in range(38,44):
    bass,mid=C[prog[i]]; v=np.interp(i,[38,43],[.65,.25]); q=[m(x) for x in mid.split()]
    for p in q: M.add(VA,at(i),p,4*b+.3,v,.6)
    M.add(VC,at(i),m(bass)+12 if m(bass)<36 else m(bass),4*b+.3,v,.5); M.add(VN,at(i),q[-1]+12,4*b+.3,v*.8,.6)
M.add(GP,at(38),0,9,.7,.5); M.add(BD,at(38),0,3,.8,.5); M.add(TI,at(38),m('G2'),2.5,1.8,.5)
for bar,bt,p,d in [(39,0,'A4',3),(39,3,'F#4',1),(40,0,'E4',2),(40,2,'D4',2),(42,0,'A4',3),(42,3,'F#4',1),(43,0,'E4',2.5),(43,2.6,'D4',6)]: M.add(P,at(bar,bt),m(p),d*b+2,.8,.6,.015)
M.add(P,at(43,2.6),m('D2'),7,.6,.5); M.add(P,at(43,2.6),m('A2'),7,.35,.5)
# Дом: тема на пианино под струнными. Двор: струны стихают перед взлётом темы.
F=M.put
for bar,bass,mid in [(17,'D2','A3 D4 F#4'),(18,'G2','G3 B3 D4'),(19,'Bb2','Bb3 D4 F4'),(20,'A2','A3 D4 E4'),(21,'G2','G3 Bb3 D4')]:
    F(VC,at(bar),m(bass)+(12 if m(bass)<43 else 0),4*b+.3,.42,.5)
    for p in mid.split(): F(VA,at(bar),m(p),4*b+.3,.42,.6)
for bar,bt,p,d in [(17,0,'A4',3),(17,3,'F#4',1),(18,0,'B4',3),(18,3,'G4',1),(19,0,'F4',2),(19,2,'D4',2),(20,0,'E4',2),(20,2,'C#4',2),(21,0,'D4',4)]:
    F(P,at(bar,bt),m(p),d*b+1.5,.8,.6,.012); F(P,at(bar,bt),m(p)-12,d*b+1.2,.35,.6,.012)
# Оставшиеся: одна виолончель и низкие струны
for bar,bass,mid in [(100,'D2','A3 D4 F4'),(101,'C2','G3 C4 E4'),(102,'Bb1','Bb3 D4 F4'),(103,'A1','A3 C#4 E4')]:
    F(VC,at(bar),m(bass)+12,4*b+.3,.4,.5)
    for p in mid.split()[:2]: F(VA,at(bar),m(p),4*b+.3,.35,.6)
for bar,bt,p,d in [(100,0,'A3',3),(100,3,'F3',1),(101,0,'E3',2),(101,2,'C3',2),(102,0,'F3',3),(102,3,'D3',1),(103,0,'C#3',4)]: F(VC,at(bar,bt)-.04,m(p),d*b+.12,.95,.55,.008)
F(BD,at(100),0,3,.6,.5)
F(GG,at(11),0,8,.7,.5)

import sys
raw={k:v.raw(2.6) for k,v in M.m.items()}
# Громкость у всех кусков одна, иначе на стыке будет ступенька.
al=np.concatenate(list(raw.values())); e=np.sqrt(signal.fftconvolve((al**2).mean(1),np.ones(R//4)/(R//4),'same').clip(1e-9)); gain=.16/np.percentile(e,90)
from scipy.ndimage import maximum_filter1d,uniform_filter1d
for k,x in raw.items():
    x=x*gain*(1.8 if k=='finale1' else 1); pk=np.abs(x).max(1)
    g=uniform_filter1d(np.minimum(1,.89/np.maximum(maximum_filter1d(pk,int(.012*R)),1e-9)),int(.010*R)); x*=g[:,None]
    f=int(2.0*R); x[-f:]*=np.cos(np.linspace(0,np.pi/2,f))[:,None]
    sf.write(f'{sys.argv[1]}/{k}.wav',x.clip(-.99,.99).astype('float32'),R,subtype='PCM_16'); print(k,round(len(x)/R,1),'с, пик',round(float(np.abs(x).max()),2),'сжатие',round(20*np.log10(g.min()),1),'дБ')
