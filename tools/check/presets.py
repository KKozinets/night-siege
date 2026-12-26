# Пресеты графики в трёх сценах: python presets.py EXE ПАПКА [набор...]   Снимки, кадр, видеокарта, процессор, память; итог в ПАПКА/итог.json
# Один запуск на набор, сцены подряд. Доли и память берутся только из тех секунд, когда сцена рисуется.
# SIZE=3840x1600, SEED=5, SECS=8 — сколько секунд мерить квартиру и крышу. Бой у всех наборов одной длины, иначе трупов было бы поровну не у всех.
import sys,os,re,json,time,threading,subprocess,psutil
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import hide
sys.stdout.reconfigure(encoding='utf8')
os.environ['NO_COLOR']='1'; exe,out=sys.argv[1:3]; Q=[int(v) for v in sys.argv[3:]] or [0,1,2,3]; os.makedirs(out,exist_ok=True)
SIZE,SEED,SECS=os.environ.get('SIZE','3840x1600'),os.environ.get('SEED','5'),float(os.environ.get('SECS',8))
SCENES=json.loads(os.environ['SCENES']) if 'SCENES' in os.environ else {
 'квартира':'--at 775,17,258,3.14,-0.05 --hour 18'.split(),
 'крыша':'--at 606.5,58,501.5,2.36,-0.2 --hour 13'.split(),
 'бой':'--at 350,9,549,0,0 --hour 13 --hold Rifle --fight 40 --steps 300 --frames 1500'.split()}
GUESS=[600,350,250,130]  # кадров в секунду, чтобы замер длился около SECS
def card(stop,rows):
    # Один nvidia-smi на весь замер: запуск на каждую пробу сам грузил бы процессор.
    p=subprocess.Popen(['nvidia-smi','--query-gpu=utilization.gpu,memory.used,power.draw,clocks.gr','--format=csv,noheader,nounits','-lms','200'],stdout=subprocess.PIPE,text=True,creationflags=0x08000000)
    for l in p.stdout:
        if stop.is_set(): break
        try: rows.append((time.time(),*map(float,l.split(','))))
        except ValueError: pass
    p.kill()
med=lambda v:sorted(v)[len(v)//2] if v else None
def one(q):
    hide.free(); G=[]; C=[]; stop=threading.Event(); threading.Thread(target=card,args=(stop,G),daemon=True).start(); time.sleep(2); began=time.time()
    a=[exe,'--seed',SEED,'--size',SIZE,'--quality',str(q)]; F=[]
    for s,k in SCENES.items():
        f=f'{out}/{s}_{q}.png'; F.append(f); os.path.exists(f) and os.remove(f)
        a+=['--shot',f]+k+([] if '--frames' in k else ['--frames',str(int(GUESS[q]*SECS))])
    log=f'{out}/{q}.log'
    def watch(pid):
        p=psutil.Process(pid)
        while not stop.is_set():
            try: c=p.cpu_times(); m=p.memory_info()
            except psutil.Error: break
            C.append((time.time(),c.user+c.system,m.private/2**30,m.wset/2**30)); stop.wait(.2)
    marks=[]  # когда игра начала замер и когда закончила: по строкам её журнала
    def tail():
        n=0
        while not stop.is_set():
            try: t=open(log,encoding='utf8',errors='replace').read()
            except OSError: t=''
            k=len(re.findall('кадр: середина',t))
            while n<k: marks.append(time.time()); n+=1
            stop.wait(.05)
    threading.Thread(target=tail,daemon=True).start()
    c,t=hide.run(a,log=log,timeout=400,started=lambda pid:threading.Thread(target=watch,args=(pid,),daemon=True).start()); time.sleep(.3); stop.set()
    if c: print(q,'код',c,t[-1500:]); sys.exit(1)
    fr=re.findall(r'кадр: середина ([\d.]+) мс, худшие 5% от ([\d.]+) мс, худший 1% от ([\d.]+)',t)
    cpu=re.findall(r'процессор: сцена ([\d.]+) мс, рисование ([\d.]+)',t); gpu=re.findall(r'треугольников (\d+) тыс.*видеокарта ([\d.]+) мс',t); pic=re.findall(r'картинка (\d+×\d+)',t); vr=re.findall(r'видеопамять (\d+) МБ, взято (\d+)',t)
    idle=[r for r in G if r[0]<began]; R=[]
    for k,s in enumerate(SCENES):
        n=int(a[a.index(F[k])+a[a.index(F[k]):].index('--frames')+1]); ms=float(fr[k][0]); end=marks[k]; start=max(end-n*ms/1000*.9,os.path.getmtime(F[k]))
        g=[r for r in G if start+.4<r[0]<end-.1]; m=[r for r in C if start<r[0]<end-.1]
        R.append(dict(набор=q,сцена=s,мс=ms,fps=round(1000/ms),fps5=round(1000/float(fr[k][1])),fps1=round(1000/float(fr[k][2])),сек=round(end-start,1),проб=len(g),
          gpu=med([r[1] for r in g]),vram=med([r[2] for r in g]) and med([r[2] for r in g])-med([r[2] for r in idle]),ватт=med([r[3] for r in g]),мгц=med([r[4] for r in g]),
          ядер=round((m[-1][1]-m[0][1])/(m[-1][0]-m[0][0]),2) if len(m)>1 else None,память=round(med([r[2] for r in m]) or 0,2),озу=round(med([r[3] for r in m]) or 0,2),
          сцена_мс=float(cpu[k][0]),рис_мс=float(cpu[k][1]),gpu_мс=float(gpu[k][1]),тыс_тр=int(gpu[k][0]),картинка=pic[k],взято=int(vr[k][1]) if k<len(vr) else None))
        print(*[f'{a}={b}' for a,b in R[-1].items()])
    print(f'набор {q}: {time.time()-began:.0f} с, без игры видеокарта {med([r[1] for r in idle])}%, видеопамять {med([r[2] for r in idle])} МБ',flush=True)
    return R
if __name__=='__main__':
    all=[r for q in Q for r in one(q)]; json.dump(all,open(f'{out}/итог.json','w',encoding='utf8'),ensure_ascii=False,indent=1)
