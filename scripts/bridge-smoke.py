"""Exercise actual WinForms providers, without touching a user's launcher/account."""
from pathlib import Path
import ctypes as c,ctypes.wintypes as w,json,os,subprocess,time,statistics
if os.environ.get('VITRINE_FOREGROUND_TESTS')!='1':
 raise SystemExit('Este teste usa janelas em primeiro plano. Use background-smoke.py/idle-smoke.py; bancada interativa exige VITRINE_FOREGROUND_TESTS=1.')
ROOT=Path(__file__).resolve().parents[1];OUT=ROOT/'artifacts/bridge-test';OUT.mkdir(parents=True,exist_ok=True)
user=c.WinDLL('user32',use_last_error=True);kernel=c.WinDLL('kernel32',use_last_error=True)
kernel.OpenProcess.argtypes=[w.DWORD,w.BOOL,w.DWORD];kernel.OpenProcess.restype=w.HANDLE
kernel.GetProcessTimes.argtypes=[w.HANDLE]+[c.POINTER(w.FILETIME)]*4;kernel.CloseHandle.argtypes=[w.HANDLE]
user.FindWindowW.argtypes=[w.LPCWSTR,w.LPCWSTR];user.FindWindowW.restype=w.HWND
user.GetWindowThreadProcessId.argtypes=[w.HWND,c.POINTER(w.DWORD)]
user.GetClassNameW.argtypes=[w.HWND,w.LPWSTR,c.c_int]
def medium_process(exe,args):
    """Run our fixture with a duplicated token explicitly lowered to medium integrity."""
    class STARTUPINFO(c.Structure):
        _fields_=[('cb',w.DWORD),('reserved',w.LPWSTR),('desktop',w.LPWSTR),('title',w.LPWSTR)]+[(n,w.DWORD) for n in ['x','y','cx','cy','xchars','ychars','fill','flags']]+[('show',w.WORD),('reserved2',w.WORD),('bytes',c.c_void_p),('stdin',w.HANDLE),('stdout',w.HANDLE),('stderr',w.HANDLE)]
    class PROCESSINFO(c.Structure):_fields_=[('process',w.HANDLE),('thread',w.HANDLE),('pid',w.DWORD),('tid',w.DWORD)]
    adv=c.WinDLL('advapi32',use_last_error=True)
    user.GetShellWindow.restype=w.HWND
    pid=w.DWORD();user.GetWindowThreadProcessId(user.GetShellWindow(),c.byref(pid));assert pid.value
    process=kernel.OpenProcess(0x1000,False,pid.value);token=w.HANDLE();primary=w.HANDLE()
    adv.OpenProcessToken.argtypes=[w.HANDLE,w.DWORD,c.POINTER(w.HANDLE)]
    adv.DuplicateTokenEx.argtypes=[w.HANDLE,w.DWORD,c.c_void_p,c.c_int,c.c_int,c.POINTER(w.HANDLE)]
    adv.CreateProcessWithTokenW.argtypes=[w.HANDLE,w.DWORD,w.LPCWSTR,w.LPWSTR,w.DWORD,c.c_void_p,w.LPCWSTR,c.POINTER(STARTUPINFO),c.POINTER(PROCESSINFO)]
    try:
        assert adv.OpenProcessToken(process,0xA,c.byref(token)),c.get_last_error()
        assert adv.DuplicateTokenEx(token,0xF01FF,None,2,1,c.byref(primary)),c.get_last_error()
        # This developer machine's Explorer may itself be elevated. Explicitly
        # lower ONLY the disposable fixture, without changing Windows policy.
        class LABEL(c.Structure):_fields_=[('sid',c.c_void_p),('attributes',w.DWORD)]
        sid=c.c_void_p();adv.ConvertStringSidToSidW.argtypes=[w.LPCWSTR,c.POINTER(c.c_void_p)]
        adv.SetTokenInformation.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD]
        assert adv.ConvertStringSidToSidW('S-1-16-8192',c.byref(sid))
        label=LABEL(sid,0x20)
        assert adv.SetTokenInformation(primary,25,c.byref(label),c.sizeof(label)+12),c.get_last_error()
        kernel.LocalFree.argtypes=[c.c_void_p];kernel.LocalFree(sid)
        info=STARTUPINFO();info.cb=c.sizeof(info);pi=PROCESSINFO()
        command=c.create_unicode_buffer(subprocess.list2cmdline([str(exe),*map(str,args)]))
        assert adv.CreateProcessWithTokenW(primary,0,str(exe),command,0x08000000,None,str(ROOT),c.byref(info),c.byref(pi)),c.get_last_error()
        kernel.CloseHandle(pi.thread)
    finally:
        for h in [process,token,primary]:
            if h:kernel.CloseHandle(h)
    class Child:
        pid=pi.pid
        def terminate(self):
            kernel.TerminateProcess.argtypes=[w.HANDLE,w.UINT];kernel.TerminateProcess(pi.process,0)
        def wait(self):
            kernel.WaitForSingleObject.argtypes=[w.HANDLE,w.DWORD];kernel.WaitForSingleObject(pi.process,5000);kernel.CloseHandle(pi.process)
    return Child()
def target(hwnd,title,exe):
    pid=w.DWORD();user.GetWindowThreadProcessId(hwnd,c.byref(pid));p=kernel.OpenProcess(0x1000,False,pid.value)
    ts=[w.FILETIME() for _ in range(4)];assert kernel.GetProcessTimes(p,*[c.byref(t) for t in ts]);kernel.CloseHandle(p)
    cls=c.create_unicode_buffer(256);user.GetClassNameW(hwnd,cls,256)
    return dict(hwnd=hwnd,pid=pid.value,born=ts[0].dwLowDateTime+(ts[0].dwHighDateTime<<32),exe=str(exe),title=title,**{'class':cls.value})
def wait_window(title):
    for _ in range(100):
        hwnd=user.FindWindowW(None,title)
        if hwnd:return hwnd
        time.sleep(.05)
    raise AssertionError('Missing fixture window: '+title)
def main():
    exe=OUT/'REDlauncher.exe';log=OUT/'actions.txt';log.write_text('')
    subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe',f'/out:{exe}','/r:System.Windows.Forms.dll','/r:System.Drawing.dll',str(ROOT/'scripts/bridge-fixture.cs')],check=True)
    app=medium_process(exe,[log]);helper=None
    try:
        t=target(wait_window('Vitrine Launcher Fixture'),'Vitrine Launcher Fixture',exe)
        helper=subprocess.Popen([str(Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))/'ui_bridge.exe')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,creationflags=0x08000000)
        def call(req):
            helper.stdin.write((json.dumps(req)+'\n').encode());helper.stdin.flush()
            data=helper.stdout.readline();assert data,'Helper closed';assert b'DO_NOT_EXPOSE_THIS' not in data;assert b'test-secret' not in data
            return json.loads(data)
        def inspect():return call(dict(command='inspect',target=t))
        snap=inspect();assert not snap['error'],snap['error'];assert len(snap['rows'])>=6,snap
        assert not any(r['name']=='Não disponível' for r in snap['rows'])
        def act(name,text=None,generation=None):
            row=next(r for r in snap['rows'] if r['name']==name)
            return call(dict(command='act',target=t,generation=generation or snap['generation'],id=row['id'],text=text))
        assert not act('Jogar')['error'];assert not act('Lembrar minha conta')['error']
        assert not act('Nome','Couch user')['error'];assert not act('Senha','test-secret')['error']
        old=snap['generation'];snap=inspect();assert act('Jogar',generation=old)['error']
        assert next(r for r in snap['rows'] if r['name']=='Lembrar minha conta')['checked']
        bad=dict(t,born=t['born']+1);assert call(dict(command='inspect',target=bad))['error']
        times=[]
        for _ in range(12):
            start=time.perf_counter();snap=inspect();times.append((time.perf_counter()-start)*1000)
        time.sleep(.2);actions=log.read_text()
        for expected in ['play','checked:True','name:Couch user','password:True']:assert expected in actions,expected
        result=dict(passed=['invoke','toggle','text','password-write-only','disabled-filter','stale-generation','recycled-window','checkbox-refresh'],inspect_ms=dict(median=round(statistics.median(times),2),max=round(max(times),2)),hwnd=t['hwnd'])
        (OUT/'result.json').write_text(json.dumps(result,indent=2));print(json.dumps(result))
    finally:
        if helper:helper.kill();helper.wait()
        app.terminate();app.wait()
if __name__=='__main__':main()
