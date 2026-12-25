# Тема меню: python tools/music/menu.py куда.wav
from orch import *
P=Inst('Keys/Upright Piano/Player_dyn1*',gain=1.5,rel=.9,pan=-.12)
VC=Inst('Strings/Cello Section/susvib/*_v1_1.wav',gain=.98,sus=True,rel=.55,att=.10,pan=.22)
VA=Inst('Strings/Viola Section/susvib/*_v1_1.wav',gain=.33,sus=True,rel=.9,att=.35,pan=.08)
VN=Inst('Strings/Violin Section/susVib/*_v1.wav',gain=.26,sus=True,rel=1.0,att=.45,pan=-.28)
CB=Inst('Strings/Solo Contrabass/SusVib/*_v1_rr1.wav',gain=.5,sus=True,rel=.8,att=.3,pan=.15)
SV=Inst('Strings/Solo Violin/Arco Vib/*_p.wav',gain=.55,sus=True,rel=.5,att=.12,pan=-.2)
G=Shot('VSCO 1 Percussion/varMetal/Gong/gong_hit_pp.wav',gain=.5); BD=Shot('VSCO 1 Percussion/drums/bass/bdrum_pp_1.wav' if os.path.exists(V+'VSCO 1 Percussion/drums/bass/bdrum_pp_1.wav') else 'VSCO 1 Percussion/drums/bass/bdrum_p_1.wav',gain=.55)
bpm=63; b=60/bpm; N=dict(C=0,D=2,E=4,F=5,G=7,A=9,B=11)
def n(s): a=N[s[0]]; k=1; 
def m(s):
    a=N[s[0]]; i=1
    if s[1] in '#b': a+=1 if s[1]=='#' else -1; i=2
    return a+12*(int(s[i:])+1)
bars=34; M=Mix(bars*4*b+5)
at=lambda bar,beat=0:(bar*4+beat)*b
# Аккорды по тактам: бас, средние голоса
H={'Dm':('D2','A3 D4 F4'),'Bb':('Bb1','Bb3 D4 F4'),'Gm':('G1','Bb3 D4 G4'),'A4':('A1','A3 D4 E4'),'A':('A1','A3 C#4 E4'),'F':('F2','A3 C4 F4'),'C':('C2','G3 C4 E4'),'Eb':('Eb2','Bb3 Eb4 G4'),'DmA':('A1','A3 D4 F4'),'Dadd':('D2','A3 E4 F4')}
prog='Dm Dm Bb Bb Gm Gm A4 A  Dm Dm Bb Bb Gm Gm A4 A  Dm C Bb F Gm Dm Eb A  Dm C Bb F Gm A4 Dm Dadd Dm Dm'.split()
# Пианино: мотив ля–фа–ми–ре, между фразами тишина
mot=[(0,0,'A4',3),(0,3,'F4',1),(1,0,'E4',2),(1,2,'D4',2),(2,0,'F4',3),(2,3,'D4',1),(3,0,'C4',4),
     (4,0,'Bb4',3),(4,3,'G4',1),(5,0,'F4',2),(5,2,'D4',2),(6,0,'E4',4),(7,0,'C#4',3)]
for off,v in ((0,.62),(8,.74)):
    for bar,bt,p,d in mot: M.add(P,at(off+bar,bt),m(p),d*b+1.2,v,.5,.018)
low={0:'D3',2:'Bb2',4:'G2',6:'A2',8:'D3',10:'Bb2',12:'G2',14:'A2'}
for k,p in low.items():
    M.add(P,at(k),m(p)-12,6*b,.55,.45); M.add(P,at(k,2),m(p),4*b,.33,.5,.02); M.add(P,at(k+1,1),m(p)+7 if k%8!=6 else m(p)+12,4*b,.3,.5,.02)
# Верхние капли во второй раз
for bar,bt,p in [(9,3,'A5'),(11,2,'F5'),(11,3,'D5'),(13,3,'Bb5'),(15,2,'E5')]: M.add(P,at(bar,bt),m(p),3*b,.26,.7,.02)
def chord(bar,name,v,vio):
    bass,mid=H[name]; M.add(CB,at(bar),m(bass),4*b,v*.9,.25)
    for i,p in enumerate(mid.split()): M.add(VA if i<2 else VA,at(bar),m(p),4*b+.15,v,.45,.02)
    if vio: M.add(VN,at(bar),m(mid.split()[-1])+12,4*b+.2,v*vio,.5,.02)
for i,c in enumerate(prog):
    if i<4: continue
    v=np.interp(i,[4,8,15,16,22,27,30,33],[.25,.55,.6,.8,1.0,1.15,.7,.35]); chord(i,c,v,0 if i<16 else (.6 if i<24 else 1.0))
# Виолончель поёт середину
mel=[(16,0,'D3',2),(16,2,'E3',1),(16,3,'F3',1),(17,0,'E3',3),(17,3,'C3',1),(18,0,'D3',2),(18,2,'F3',2),(19,0,'A3',4),(20,0,'Bb3',2),(20,2,'A3',1),(20,3,'G3',1),(21,0,'F3',2),(21,2,'D3',2),(22,0,'G3',2),(22,2,'Bb3',2),(23,0,'A3',4),
     (24,0,'D4',2),(24,2,'C4',1),(24,3,'A3',1),(25,0,'G3',2),(25,2,'C4',2),(26,0,'Bb3',2),(26,2,'A3',1),(26,3,'F3',1),(27,0,'A3',4),(28,0,'G3',2),(28,2,'Bb3',2),(29,0,'A3',2),(29,2,'E3',2),(30,0,'D3',7)]
for bar,bt,p,d in mel: M.add(VC,at(bar,bt)-.05,m(p),d*b+.12,np.interp(bar,[16,24,27,30],[.8,1.05,1.0,.7]),.42,.008)
# Скрипка отвечает сверху
for bar,bt,p,d in [(25,0,'E5',3),(25,3,'D5',1),(27,0,'C5',2),(27,2,'A4',2),(29,0,'D5',2),(29,2,'C#5',2),(30,0,'D5',4)]: M.add(SV,at(bar,bt)-.04,m(p),d*b+.1,.6,.6)
# Пианино под виолончелью: ровные половинные, потом последний мотив
for i in range(16,30):
    _,mid=H[prog[i]]; q=mid.split()
    for j,k in enumerate((0,1,2,1)): M.add(P,at(i,j+.0),m(q[k]),2*b,.27 if j else .36,.4,.012)
for bar,bt,p,d in [(31,0,'A4',3),(31,3,'F4',1),(32,0,'E4',2),(32,2,'D4',5)]: M.add(P,at(bar,bt)+.03*bt,m(p),d*b+1.5,.6,.6,.02)
M.add(P,at(32,2),m('D2'),7,.5,.5)
for t,v in ((0,.55),(8,.5),(16,.9),(24,1.0),(30,.6)): M.add(G,at(t),0,9,v*.5,.4); 
for t in (15,23): M.add(BD,at(t,2),0,3,.5,.4)
import sys
M.out(sys.argv[1],secs=3.0,lufs=.13)
