# python bench.py EXE имя ["ключи"]  — три места днём и ночью; снимки и числа
import sys,os,re,json
sys.path.insert(0,'C:/Users/User/.gemini/antigravity/scratch/night-siege/target-wt/tools'); import load
from PIL import Image
sys.stdout.reconfigure(encoding='utf8'); exe,name=sys.argv[1:3]; extra=(sys.argv[3] if len(sys.argv)>3 else '--phone').split()
out='C:/Users/User/AppData/Local/Temp/claude/s/409793259271/scratchpad/bench'; os.makedirs(out,exist_ok=True)
P=[('центр','648,9,498,-0.75,0.02'),('жилой','398,9,734,2.4,0.03'),('окраина','226,9,600,-1.3,0.02')]
H=[('день','13'),('ночь','1')]
a=[exe,'--seed','3','--size','2340x1080']+extra
S=[]
for p,at in P:
    for h,t in H:
        f=f'{out}/{name}_{len(S)}.png'; S.append((p,h,f)); a+=['--shot',f,'--at',at,'--hour',t,'--steps','30','--frames','300','--hold','Pistol']+(['--light'] if h=='ночь' else [])
c,t,r=load.measure(a,600,{'NO_COLOR':'1'})
open(f'{out}/{name}.log','w',encoding='utf8').write(t)
if c: print(c,t[-1500:]); sys.exit()
fr=re.findall(r'середина ([\d.]+)',t); m=re.findall(r'замер: видно сеток (\d+), вызовов около (\d+), столбов (\d+); процессор: сцена ([\d.]+) мс, рисование ([\d.]+) мс; картинка (\S+?)(?:; видеопамять (\d+) МБ, взято (\d+) МБ)?(?:; сетки в видеопамяти (\d+) МБ)?\n',t); q=re.findall(r'треугольников (\d+) тыс., точек закрашено (\d+) тыс., видеокарта ([\d.]+)',t)
print(f'{"место":16}{"кадр":>7}{"вызовы":>8}{"столбы":>8}{"сцена":>7}{"рисов.":>7}{"тыс.тр":>8}{"тыс.точ":>9}{"GPU мс":>8}{"вид.МБ":>8}{"сеткиМБ":>8}')
for k,(p,h,f) in enumerate(S):
    x,y=m[k],q[k]; print(f'{p+" "+h:16}{fr[k]:>7}{x[1]:>8}{x[2]:>8}{x[3]:>7}{x[4]:>7}{y[0]:>8}{y[1]:>9}{y[2]:>8}{x[6]:>8}{x[8]:>8}')
print('картинка',m[0][5],'|',re.findall(r'город: (.*)',t)[-1:],'|',{k:round(v,2) for k,v in r.items()})
W,Hh=1170,540; o=Image.new('RGB',(W*2,Hh*3))
for i,(_,_,f) in enumerate(S): o.paste(Image.open(f).convert('RGB').resize((W,Hh),Image.LANCZOS),(i%2*W,i//2*Hh))
o.save(f'{out}/{name}.png')
