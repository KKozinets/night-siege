# Запуск копий игры на отдельном рабочем столе Windows: курсор и окна человека не трогаются.
import sys; sys.stdout.reconfigure(encoding="utf8")
import os,subprocess,ctypes,time,sys,shutil
from ctypes import wintypes as w
from PIL import Image
S=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,S); import hide; hide.free()
EXE=os.environ.get('NIGHT_SIEGE_EXE') or os.path.abspath(os.path.join(S,'..','..','target','release','night-siege.exe'))
u=ctypes.WinDLL('user32',use_last_error=True); gd=ctypes.windll.gdi32; k32=ctypes.WinDLL('kernel32',use_last_error=True)
u.CreateDesktopW.restype=w.HANDLE; u.CreateDesktopW.argtypes=[w.LPCWSTR,w.LPVOID,w.LPVOID,w.DWORD,w.DWORD,w.LPVOID]; u.SetThreadDesktop.argtypes=[w.HANDLE]
u.PrintWindow.argtypes=[w.HWND,w.HDC,w.UINT]; u.GetDC.restype=w.HDC; u.GetDC.argtypes=[w.HWND]; u.ReleaseDC.argtypes=[w.HWND,w.HDC]
gd.CreateCompatibleDC.restype=w.HDC; gd.CreateCompatibleDC.argtypes=[w.HDC]; gd.CreateCompatibleBitmap.restype=w.HBITMAP; gd.CreateCompatibleBitmap.argtypes=[w.HDC,ctypes.c_int,ctypes.c_int]
gd.SelectObject.argtypes=[w.HDC,w.HGDIOBJ]; gd.DeleteObject.argtypes=[w.HGDIOBJ]; gd.DeleteDC.argtypes=[w.HDC]
gd.GetDIBits.argtypes=[w.HDC,w.HBITMAP,w.UINT,w.UINT,w.LPVOID,w.LPVOID,w.UINT]
u.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]; u.SendMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
ctypes.windll.shcore.SetProcessDpiAwareness(2)
DESK='nstest'; hd=u.CreateDesktopW(DESK,None,None,0,0x10000000,None); assert hd,ctypes.get_last_error(); assert u.SetThreadDesktop(hd),ctypes.get_last_error()
class SI(ctypes.Structure): _fields_=[('cb',w.DWORD),('r',w.LPWSTR),('desk',w.LPWSTR),('title',w.LPWSTR)]+[(f'd{i}',w.DWORD) for i in range(8)]+[('sw',w.WORD),('c2',w.WORD),('p2',w.LPVOID),('i',w.HANDLE),('o',w.HANDLE),('e',w.HANDLE)]
class PI(ctypes.Structure): _fields_=[('p',w.HANDLE),('t',w.HANDLE),('pid',w.DWORD),('tid',w.DWORD)]
ALL=[]
class G:
    def __init__(s,name,args='',fresh=True,exe=EXE):
        s.name=name; home=f'{S}\\home_{name}'
        if fresh and os.path.isdir(home): shutil.rmtree(home)
        s.dir=home+'\\Night Siege'; os.makedirs(s.dir,exist_ok=True); s.home=home; open(s.dir+'\\name.txt','w',encoding='utf8').write(name); open(s.dir+'\\settings.txt','w').write('sound=0\n'); open(s.dir+'\\graphics.txt','w').write('preset 0\nrate 0\n'); log=f'{S}\\{name}.log'; s.log=log
        import msvcrt
        s.f=open(log,'w'); h=msvcrt.get_osfhandle(s.f.fileno()); os.set_handle_inheritable(h,True)
        env=dict(os.environ,APPDATA=home,NO_COLOR='1',RUST_LOG='night_siege=debug,wgpu=error,warn'); blk=''.join(f'{a}={b}\0' for a,b in env.items())+'\0'
        si=SI(); si.cb=ctypes.sizeof(SI); si.desk='winsta0\\'+DESK; si.d7=0x100; si.o=h; si.e=h; s.pi=PI()
        ok=k32.CreateProcessW(exe,ctypes.create_unicode_buffer(f'"{exe}" {args}'),None,None,True,0x400|0x08000000,ctypes.create_unicode_buffer(blk),S,ctypes.byref(si),ctypes.byref(s.pi))
        assert ok,ctypes.get_last_error(); s.pid=s.pi.pid; ALL.append(s)
    def alive(s): c=w.DWORD(); k32.GetExitCodeProcess(w.HANDLE(s.pi.p),ctypes.byref(c)); return c.value==259
    def find(s):
        r=[]
        @ctypes.WINFUNCTYPE(ctypes.c_bool,w.HWND,w.LPARAM)
        def f(h,_):
            p=w.DWORD(); u.GetWindowThreadProcessId(h,ctypes.byref(p))
            if p.value==s.pid and u.IsWindowVisible(h):
                c=w.RECT(); u.GetClientRect(h,ctypes.byref(c)); r.append((c.right*c.bottom,h,c.right,c.bottom))
            return True
        u.EnumDesktopWindows(w.HANDLE(hd),f,0); return max(r) if r else None
    def wait(s,t=40):
        e=time.time()+t
        while time.time()<e:
            if s.find(): time.sleep(2); return True
            time.sleep(.3)
        return False
    def shot(s,n):
        _,h,W,H=s.find(); dc=u.GetDC(h); m=gd.CreateCompatibleDC(dc); b=gd.CreateCompatibleBitmap(dc,W,H); gd.SelectObject(m,b); u.PrintWindow(h,m,3)
        class BI(ctypes.Structure): _fields_=[('s',w.DWORD),('w',w.LONG),('h',w.LONG),('p',w.WORD),('b',w.WORD),('c',w.DWORD),('i',w.DWORD),('x',w.LONG),('y',w.LONG),('u',w.DWORD),('v',w.DWORD)]
        bi=BI(40,W,-H,1,32); buf=ctypes.create_string_buffer(W*H*4); gd.GetDIBits(m,b,0,H,buf,ctypes.byref(bi),0)
        im=Image.frombuffer('RGB',(W,H),buf,'raw','BGRX',0,1); im.save(S+f'\\{n}.png'); gd.DeleteObject(b); gd.DeleteDC(m); u.ReleaseDC(h,dc); return W,H,im.getextrema()
    def click(s,x,y):
        a,h,W,H=s.find(); k=H/1080; x=int(x*k); y=int(y*k); l=(y<<16)|x
        for m,wp in ((0x200,0),(0x200,0),(0x201,1),(0x202,0)): u.PostMessageW(h,m,wp,l); time.sleep(.2)
    def down(s,v): u.PostMessageW(s.find()[1],0x100,v,1|(u.MapVirtualKeyW(v,0)<<16))
    def up(s,v): u.PostMessageW(s.find()[1],0x101,v,1|(u.MapVirtualKeyW(v,0)<<16)|0xC0000000)
    def key(s,v,t=.12):
        v=ord(v) if isinstance(v,str) else v; s.down(v); time.sleep(t); s.up(v)
    def focus(s): h=s.find()[1]; u.SendMessageW(h,0x7,0,0)
    def text(s,t):
        h=s.find()[1]
        for c in t: u.PostMessageW(h,0x102,ord(c),1); time.sleep(.05)
    def state(s):
        b=open(s.log,encoding='utf8',errors='replace').read()[-20000:]; l=[x for x in b.splitlines() if 'место ' in x]
        return l[-1].split('место ')[1] if l else None
    def kill(s):
        if s.alive(): k32.TerminateProcess(w.HANDLE(s.pi.p),1)
        s.f.close()
def wide(*names,out):
    ims=[Image.open(f'{S}\\{n}.png') for n in names]; W=sum(i.width for i in ims); c=Image.new('RGB',(W,ims[0].height)); x=0
    for i in ims: c.paste(i,(x,0)); x+=i.width
    c.thumbnail((2000,1200)); c.save(f'{S}\\{out}.png')
if __name__=='__main__':
    try: exec(open(sys.argv[1],encoding='utf8').read())
    finally:
        for g in ALL: g.kill()
