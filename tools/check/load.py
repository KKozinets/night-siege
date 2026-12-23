# Нагрузка игры: python load.py ПРОГРАММА ключи... Печатает кадр, долю видеокарты, ядра процессора и память, пока игра рисует.
# Следит за процессом по номеру, поэтому другие запущенные копии замеру не мешают. Видеокарта общая: её доля — вместе со всеми, кто рисует.
# SECS=60 — снять программу через столько секунд (для партии без --shot, она сама не кончается).
import sys,os,threading,time,subprocess,psutil,re
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import hide
def gpu():
    o=subprocess.run(['nvidia-smi','--query-gpu=utilization.gpu,clocks.gr,memory.used','--format=csv,noheader,nounits'],capture_output=True,text=True,creationflags=0x08000000).stdout; return [float(v) for v in o.split(',')]
def measure(args,secs=900,env={}):
    """Запуск с замером: код, вывод, числа (ядра, память сейчас и худшая ГБ, рабочий набор ГБ, видеокарта %, МГц, видеопамять МБ)."""
    hide.free()
    S=[]; stop=threading.Event(); idle=[gpu() for _ in range(3)]
    def watch(pid):
        p=psutil.Process(pid); last=None
        while not stop.is_set():
            try: c=p.cpu_times(); m=p.memory_info()
            except psutil.Error: break
            t=time.time(); c=c.user+c.system
            if last: S.append(((c-last[1])/(t-last[0]),m.private/1e9,m.wset/1e9,*gpu()))
            last=(t,c); stop.wait(.7)
    old={k:os.environ.get(k) for k in env}; os.environ.update(env)
    try: c,t=hide.run(args,timeout=secs,started=lambda pid:threading.Thread(target=watch,args=(pid,),daemon=True).start())
    finally:
        stop.set()
        for k,v in old.items():
            if v is None: os.environ.pop(k,None)
            else: os.environ[k]=v
    half=S[len(S)//2:]; med=lambda i:sorted(s[i] for s in half)[len(half)//2] if half else 0.0
    base=sorted(i[2] for i in idle)[1]
    return c,t,dict(cores=med(0),mem=med(1),peak=max([s[1] for s in S],default=0.0),wset=med(2),gpu=med(3),mhz=med(4),vram=med(5)-base,idle=sorted(i[0] for i in idle)[1])
if __name__=='__main__':
    sys.stdout.reconfigure(encoding='utf8'); c,t,r=measure(sys.argv[1:],int(os.environ.get('SECS',900)))
    fr=re.findall(r'(?:кадр|замер|столбов).*',t); print('\n'.join(fr) if fr else (c,t[-600:]))
    print(f"ядер процессора {r['cores']:.2f}, память {r['mem']:.2f} ГБ (худшая {r['peak']:.2f}, в ОЗУ {r['wset']:.2f}), видеокарта {r['gpu']:.0f}% на {r['mhz']:.0f} МГц (без игры {r['idle']:.0f}%), видеопамять занята {r['vram']:.0f} МБ")
