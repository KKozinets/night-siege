# Инструменты для музыки, которую игра сочиняет на ходу (src/music.rs): отдельные ноты в моно.
# python tools/music/kit.py папка  — пишет kit-*.wav и печатает ноты (полутоны от ля 55 Гц) для src/music.rs.
import sys
from orch import *
CB=Inst('Strings/Solo Contrabass/SusVib/*_v1_rr1.wav',sus=True,rel=1.6,att=.5)
VC=Inst('Strings/Cello Section/susvib/*_v1_1.wav',sus=True,rel=1.6,att=.4)
VA=Inst('Strings/Viola Section/susvib/*_v1_1.wav',sus=True,rel=1.6,att=.5)
CS=Inst('Strings/Cello Section/spic/*_v2_RR*.wav',rel=.2)
VT=Inst('Strings/Violin Section/Trem/*_v1.wav',sus=True,rel=1.4,att=1.2)
HN=Inst('Brass/F Horn/sus/*_v3_1.wav',sus=True,rel=1.1,att=.03)
TB=Inst('Brass/Tenor Trombone/sus/*_v3_1.wav',sus=True,rel=1.1,att=.02)
P=Inst('Keys/Upright Piano/Player_dyn1*',rel=1.2)
B='VSCO 1 Percussion/drums/bass/'
BD=[Shot(B+f) for f in ('bdrum_f_1.wav','bdrum_ff_1.wav','bdrum_mp_1.wav')]
TI=[read(p) for p in sorted(glob.glob(V+'Percussion/Timpani/Timpani1_Hit_v*_rr*'))[-2:]]
def both(*n):
    k=max(map(len,n)); o=np.zeros((k,2))
    for x in n: o[:len(x)]+=x
    return o
def drum(k):
    x=BD[k].note(0,1.4); t=TI[k%2]; t=t[:int(1.4*R)]/np.abs(t).max()*.3; r=np.linspace(1,0,len(t))[:,None]
    return both(x,t*r)
KIT=dict(
    bow=[(n,(CB if n<3 else VC if n<27 else VA).note(33+n,5.2)) for n in (0,3,7,11,15,19,23,27,31)],
    keys=[(n,P.note(33+n,2.8)) for n in (24,28,32,36,40,44)],
    jab=[(n,CS.note(33+n,.45)) for n in (8,8,12,12,16,16,20,20,25,25,30,30)],
    drum=[(0,drum(k)) for k in range(3)],
    # Обод: тот же барабан без низа, короткий сухой щелчок.
    rim=[(0,signal.sosfilt(signal.butter(3,900,'high',fs=R,output='sos'),BD[k].note(0,.22),axis=0)) for k in range(2)],
    horn=[(n,both(HN.note(33+n+12,1.9),TB.note(33+n,1.9,.8))) for n in (-4,0,3,7)],
    shiver=[(43,both(VT.note(76,3.4),VT.note(77,3.4,.8),VT.note(83,3.4,.5)))],
)
for name,notes in KIT.items():
    parts=[]
    for n,x in notes:
        x=x.mean(1); x=x/np.abs(x).max()*.9; f=min(int(.12*R),len(x)//3); x[-f:]*=np.cos(np.linspace(0,np.pi/2,f))**2; parts.append((n,x))
    np.savez(f'{sys.argv[1]}/kit-{name}.npz',*[p[1] for p in parts]); print(name,[p[0] for p in parts],round(sum(len(p[1]) for p in parts)/R,1),'с')
