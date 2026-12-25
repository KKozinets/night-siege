# Оркестр из записей VSCO 2 Community Edition (CC0): ноты -> стерео. Высота каждой записи измеряется, а не берётся из имени.
# Папка с записями — в переменной VSCO: https://github.com/sgossner/VSCO-2-CE
import os,re,glob
import numpy as np, soundfile as sf
from scipy import signal
R=44100; V=os.environ['VSCO'].rstrip('/\\')+'/'
NAMES={'C':0,'C#':1,'D':2,'D#':3,'E':4,'F':5,'F#':6,'G':7,'G#':8,'A':9,'A#':10,'B':11}
def read(p):
    x,r=sf.read(p,always_2d=True,dtype='float32')
    if x.shape[1]==1: x=np.repeat(x,2,1)
    if r!=R:
        g=np.gcd(int(r),R); x=signal.resample_poly(x,R//g,r//g,axis=0).astype('float32')
    m=np.abs(x).max(1); on=int(np.argmax(m>m.max()*0.02)); return x[max(0,on-int(.004*R)):]
def f0(x,guess=None):
    """Высота в полутонах MIDI: сумма гармоник по спектру, рядом с guess, если он есть."""
    m=x.mean(1); a=int(.12*R); seg=m[a:a+R]; 
    if len(seg)<R//2: seg=m[:R]
    S=np.abs(np.fft.rfft(seg*np.hanning(len(seg)),1<<18)); S=np.log1p(S/S.max()*300)
    c=np.arange(21,109,.05) if guess is None else np.arange(guess-.7,guess+.7,.02)
    hz=440*2**((c-69)/12); score=np.zeros(len(c))
    for h in range(1,9): score+=np.interp(hz*h,np.arange(len(S))*R/(1<<18),S)*(.86**h)
    if guess is None:
        for h in (1.5,2.5,.5): score-=.35*np.interp(hz*h,np.arange(len(S))*R/(1<<18),S)
    return float(c[np.argmax(score)])
class Inst:
    def __init__(s,pat,gain=1,sus=False,pan=0,rel=.25,att=0,piano=False):
        s.gain,s.sus,s.pan,s.rel,s.att=gain,sus,pan,rel,att; s.map={}; s.cache={}
        raw=[]
        for p in sorted(glob.glob(V+pat)):
            m=re.search(r'_([A-G]#?)(\d)_',os.path.basename(p))
            raw.append((p,None if not m else NAMES[m[1]]+12*(int(m[2])+1)))
        assert raw,pat
        if raw[0][1] is not None:
            off=[f0(read(p))-n for p,n in raw]; k=int(np.median(np.round(np.array(off)/12)))*12
            for p,n in raw: s.map.setdefault(n+k,[]).append((p,f0(read(p),n+k)))
            print(pat[-40:],'октава',k//12,'ноты',min(s.map),max(s.map))
        else:
            for p,_ in raw:   # пианино: номер файла -> клавиша, шаг два номера на четыре полутона
                k=21+2*int(p[-7:-4]); x=read(p); v=k if k<41 else f0(x,k); s.map.setdefault(k,[]).append((p,v))
            print(pat[-40:],sorted(s.map))
        s.rr=0
    def smp(s,p):
        if p not in s.cache: x=read(p); s.cache[p]=x/np.sqrt((x[int(.05*R):int(.6*R)]**2).mean())*.1
        return s.cache[p]
    def note(s,n,dur,vel=1):
        k=min(s.map,key=lambda k:(abs(k-n)+(.3 if k<n else 0))); v=s.map[k]; s.rr+=1; p,real=v[s.rr%len(v)]
        x=s.smp(p); sp=2**((n-real)/12); need=int((dur+s.rel)*R)
        if s.sus and len(x)/sp<need:       # петля из середины с наложением
            a,b=int(len(x)*.35),int(len(x)*.72); f=int(.35*R); f=min(f,(b-a)//3); body=x[a:b].copy(); w=np.linspace(0,1,f)[:,None]
            out=x[:b].copy()
            while len(out)/sp<need+R: out=np.concatenate([out[:-f],out[-f:]*np.cos(w*np.pi/2)+body[:f]*np.sin(w*np.pi/2),body[f:]])
            x=out
        t=np.arange(min(need,int((len(x)-2)/sp)))*sp; i=t.astype(int); fr=(t-i)[:,None]; y=x[i]*(1-fr)+x[i+1]*fr
        e=np.ones(len(y)); r=min(int(s.rel*R),len(y)); e[-r:]*=np.cos(np.linspace(0,np.pi/2,r))**2
        if s.att: a=min(int(s.att*R),len(y)); e[:a]*=np.sin(np.linspace(0,np.pi/2,a))**2
        l,q=np.cos((s.pan+1)*np.pi/4)*1.414,np.sin((s.pan+1)*np.pi/4)*1.414
        return y*e[:,None]*vel*s.gain*np.array([l,q])
class Shot:
    def __init__(s,*names,gain=1,pan=0): s.x=[read(V+n) for n in names]; s.x=[x/np.abs(x).max()*.5*gain for x in s.x]; s.k=0
    def note(s,n,dur,vel=1):
        s.k+=1; x=s.x[s.k%len(s.x)]; x=x[:int(dur*R)] if dur else x; x=x.copy(); r=min(int(.4*R),len(x)//2); x[-r:]*=np.linspace(1,0,r)[:,None]**2; return x*vel
class Mix:
    def __init__(s,secs): s.dry=np.zeros((int(secs*R),2)); s.wet=np.zeros_like(s.dry); s.rng=np.random.default_rng(4)
    def add(s,inst,t,n,dur,vel=1,send=.35,loose=.010):
        y=inst.note(n,dur,vel*(1+s.rng.normal()*.05)); a=max(0,int((t+s.rng.normal()*loose)*R)); m=min(len(y),len(s.dry)-a)
        if m>0: s.dry[a:a+m]+=y[:m]; s.wet[a:a+m]+=y[:m]*send
    def raw(s,secs):
        n=int(secs*1.3*R); g=np.random.default_rng(9); t=np.arange(n)/R; ir=np.zeros((n,2))
        for c in range(2):
            w=g.normal(size=n); lo=signal.sosfilt(signal.butter(1,900,'low',fs=R,output='sos'),w); hi=signal.sosfilt(signal.butter(1,[900,6500],'band',fs=R,output='sos'),w)
            ir[:,c]=lo*10**(-3*t/secs)*1.0+hi*10**(-3*t/(secs*.62))
        ir*=np.clip(t/.03,0,1)[:,None]; ir[:int(.018*R)]=0; ir/=np.sqrt((ir**2).sum(0)); 
        wet=signal.sosfilt(signal.butter(2,140,'high',fs=R,output='sos'),s.wet,axis=0)
        x=s.dry+signal.fftconvolve(wet,ir,axes=0)[:len(s.dry)]
        x=signal.sosfilt(signal.butter(2,28,'high',fs=R,output='sos'),x,axis=0)
        return x+.45*signal.sosfilt(signal.butter(1,3500,'high',fs=R,output='sos'),x,axis=0)
    def out(s,path,secs=2.6,peak=.89,drive=1.0,lufs=.11):
        x=s.raw(secs)
        e=np.sqrt(signal.fftconvolve((x**2).mean(1),np.ones(R//4)/(R//4),'same').clip(1e-9)); x*=lufs/np.percentile(e,90)*drive
        # мягкий ограничитель с заглядыванием
        pk=np.abs(x).max(1); from scipy.ndimage import maximum_filter1d,uniform_filter1d
        g=np.minimum(1,peak/np.maximum(maximum_filter1d(pk,int(.012*R)),1e-9)); g=uniform_filter1d(g,int(.010*R)); x*=g[:,None]
        f=int(2.5*R); x[-f:]*=np.cos(np.linspace(0,np.pi/2,f))[:,None]; x[:200]*=np.linspace(0,1,200)[:,None]
        sf.write(path,x.astype('float32').clip(-.99,.99),R,subtype='PCM_16'); print(path,round(len(x)/R,1),'с; пик',round(float(np.abs(x).max()),2),'сжатие до',round(20*np.log10(g.min()),1),'дБ'); return x
