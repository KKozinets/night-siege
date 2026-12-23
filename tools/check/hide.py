# hide.py: run(args) запускает программу на скрытом рабочем столе и ждёт её. Окна не видны человеку и не отбирают фокус.
# Из консоли: python hide.py программа ключи...
import ctypes,os,subprocess,sys
from ctypes import wintypes as w
u=ctypes.WinDLL('user32',use_last_error=True); k=ctypes.WinDLL('kernel32',use_last_error=True)
u.CreateDesktopW.restype=w.HANDLE; u.CreateDesktopW.argtypes=[w.LPCWSTR,w.LPVOID,w.LPVOID,w.DWORD,w.DWORD,w.LPVOID]
k.WaitForSingleObject.argtypes=[w.HANDLE,w.DWORD]; k.GetExitCodeProcess.argtypes=[w.HANDLE,w.LPVOID]
class SI(ctypes.Structure): _fields_=[('cb',w.DWORD),('r',w.LPWSTR),('desk',w.LPWSTR),('title',w.LPWSTR)]+[(f'd{i}',w.DWORD) for i in range(8)]+[('sw',w.WORD),('c2',w.WORD),('p2',w.LPVOID),('i',w.HANDLE),('o',w.HANDLE),('e',w.HANDLE)]
class PI(ctypes.Structure): _fields_=[('p',w.HANDLE),('t',w.HANDLE),('pid',w.DWORD),('tid',w.DWORD)]
def quiet():
    # Без звука: у запуска своя папка настроек, где громкость ноль. Папка игры пользователя не трогается.
    import tempfile
    home=os.path.join(tempfile.gettempdir(),'nstest_quiet'); d=os.path.join(home,'Night Siege'); os.makedirs(d,exist_ok=True)
    open(os.path.join(d,'settings.txt'),'w').write('sound=0\n'); os.environ['APPDATA']=home
def free():
    # Человек играет или смотрит на весь экран: игру не запускать, она заберёт видеокарту.
    import subprocess
    n=ctypes.c_int(); ctypes.windll.shell32.SHQueryUserNotificationState(ctypes.byref(n))
    if n.value in (2,3,4) or 'cs2.exe' in subprocess.run(['tasklist'],capture_output=True,text=True,errors='replace',creationflags=0x08000000).stdout.lower():
        raise SystemExit('ОТКАЗ: автор сейчас играет. Night Siege не запускать, снимки и замеры отложить.')
    os.environ['NIGHT_SIEGE_LOOPBACK']='1'
def run(args,log=None,timeout=600,started=None):
    free(); quiet()
    import msvcrt,tempfile
    hd=u.CreateDesktopW('nstest',None,None,0,0x10000000,None); assert hd
    f=open(log or os.path.join(tempfile.gettempdir(),f'hide_{os.getpid()}.log'),'w+',encoding='utf8',errors='replace'); h=msvcrt.get_osfhandle(f.fileno()); os.set_handle_inheritable(h,True)
    si=SI(); si.cb=ctypes.sizeof(SI); si.desk='winsta0\\nstest'; si.d7=0x100; si.o=h; si.e=h; pi=PI()
    if not k.CreateProcessW(None,ctypes.create_unicode_buffer(subprocess.list2cmdline(args)),None,None,True,0x08000000,None,None,ctypes.byref(si),ctypes.byref(pi)): raise OSError(ctypes.get_last_error())
    if started: started(pi.pid)
    if k.WaitForSingleObject(pi.p,timeout*1000)!=0: k.TerminateProcess(w.HANDLE(pi.p),1)
    c=w.DWORD(); k.GetExitCodeProcess(pi.p,ctypes.byref(c)); f.seek(0); t=f.read(); f.close(); return c.value,t
if __name__=='__main__':
    c,t=run(sys.argv[1:]); sys.stdout.reconfigure(encoding='utf8'); print(t[-3000:]); sys.exit(c)
