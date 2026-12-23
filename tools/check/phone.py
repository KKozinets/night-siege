# Все экраны в пропорциях телефона: python phone.py РЕПО ИМЯ
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from hide import run
from PIL import Image,ImageDraw
sys.stdout.reconfigure(encoding='utf8'); repo,name=sys.argv[1:3]; out=os.path.dirname(os.path.abspath(__file__))+'/phone'; os.makedirs(out,exist_ok=True)
A=[('home','--menu home'),('new','--menu new'),('mhelp','--menu help'),('mset','--menu settings'),('net','--menu net'),
('play','--kit --row --hold Pistol --body 4 --state 36,80,15,50'),('bag','--kit --bag'),('map','--kit --map'),('journal','--kit --journal'),('pause','--pause'),('help','--help'),('set','--settings'),('end','--end')]
a=[repo+'/target/release/night-siege.exe','--seed','3','--size','2340x1080','--quality','0','--touch']
for n,k in A: a+=['--shot',f'{out}/{n}.png']+k.split()
c,t=run(a)
if c: print(c,t[-1500:])
W,H=1170,540; o=Image.new('RGB',(W*2,H*((len(A)+1)//2)))
for i,(n,_) in enumerate(A):
    p=f'{out}/{n}.png'
    if os.path.exists(p): o.paste(Image.open(p).convert('RGB').resize((W,H),Image.LANCZOS),(i%2*W,i//2*H))
o.crop((0,0,W*2,H*4)).save(f'{out}/{name}_1.png'); o.crop((0,H*4,W*2,H*7)).save(f'{out}/{name}_2.png')
