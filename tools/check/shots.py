# Снимки игры одним запуском, без окон на экране.
# python shots.py ПАПКА_РЕПО ПАПКА_ВЫХОДА имя сид столбцов "x,y,z,поворот,наклон[@час]" ...      готовый лист: ВЫХОД/имя.png
# python shots.py РЕПО ВЫХОД имя сид столбцов "дом:слово#номер/угол:высота_глаз:отступ" ...       угол 0..7 вокруг участка из peek
# Земля на y=8, первый этаж y=9, глаза стоящего на земле y=10.6. Поворот 0 смотрит на -z, π/2 на -x.
import sys,os,math,subprocess
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from hide import run
from PIL import Image
sys.stdout.reconfigure(encoding='utf8')
repo,out,name,seed,cols=sys.argv[1:5]+[int(sys.argv[5])]; os.makedirs(out,exist_ok=True); P=None
a=[repo+'/target/release/night-siege.exe','--seed',seed,'--size','1280x720','--quality',os.environ.get('Q','2'),'--set','scale=4']; fs=[]
for i,q in enumerate(sys.argv[6:]):
    q,_,hour=q.partition('@')
    if q.startswith('дом:'):
        if P is None: P=[l.split(' ',4) for l in subprocess.run([repo+'/target/release/examples/peek.exe',seed],capture_output=True,encoding='utf8').stdout.splitlines()]
        _,wd,eye,off=q.split(':'); wd,_,c=wd.partition('/'); wd,_,n=wd.partition('#'); m=[p for p in P if wd in p[4]]; print(i,m[int(n or 0)],'из',len(m))
        x0,z0,x1,z1=map(int,m[int(n or 0)][:4]); cx,cz=(x0+x1)/2,(z0+z1)/2; r=max(x1-x0,z1-z0)/2+float(off)
        sx,sz=[(-1,-1),(1,-1),(1,1),(-1,1),(0,-1.3),(1.3,0),(0,1.3),(-1.3,0)][int(c or 0)]; x,z=cx+sx*r*.8,cz+sz*r*.8; y=9+float(eye); dx,dz=cx-x,cz-z
        q=f'{x:.1f},{y:.1f},{z:.1f},{math.atan2(-dx,-dz):.3f},{math.atan2(14-y,math.hypot(dx,dz)):.3f}'
    f=f'{out}/{name}_{i}.png'; fs.append(f); a+=['--shot',f,'--at',q,'--hour',hour or '13','--bare','--frames','120']
c,t=run(a)
if c: print(t[-1500:])
W,H=960,540; o=Image.new('RGB',(W*cols,H*((len(fs)+cols-1)//cols)))
for i,f in enumerate(fs): o.paste(Image.open(f).convert('RGB').resize((W,H),Image.LANCZOS),(i%cols*W,i//cols*H))
o.save(f'{out}/{name}.png'); print(f'{out}/{name}.png')
