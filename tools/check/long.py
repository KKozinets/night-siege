# Длинная партия: бот играет через настоящего клиента. Снимок раз в минуту, следим за памятью, ошибками и сменой состояния.
import re
os.environ['NS_BOT']='1'
if len(sys.argv)>2 and sys.argv[2]=='god': os.environ['NS_GOD']='1'
P=os.environ.get('NIGHT_SIEGE_EXE') or os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','target','release','night-siege.exe'))
M=int(os.environ.get('MINUTES','40'))
g=G('Bot',exe=P); g.wait(); time.sleep(4); g.shot('bot_menu')
g.click(*eval(os.environ.get('CLICK','(145,640)'))); time.sleep(2); g.shot('bot_new'); g.click(160,912)
t0=time.time(); n=0; last=None; same=0
def mem():
    o=subprocess.run(['tasklist','/fi',f'PID eq {g.pid}','/fo','csv','/nh'],capture_output=True,text=True,errors='replace').stdout
    return o.strip().split('","')[-1].strip('"\n') if o else '?'
while time.time()-t0<M*60 and g.alive():
    time.sleep(60); n+=1; st=g.state()
    if not g.alive(): break
    try: g.shot(f'bot_{n:02}')
    except Exception as e: print('снимок не вышел',e)
    same=same+1 if st==last else 0; last=st
    print(n,mem(),st,'СТОИТ' if same>1 else '',flush=True)
print('жива' if g.alive() else 'УПАЛА')
for l in open(g.log,encoding='utf8',errors='replace'):
    if re.search('ERROR|panick|WARN',l): print(l.strip()[:300])
