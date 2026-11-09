"""Real supervisor processes, real Win32 recovery buttons, isolated data and fake games."""
from pathlib import Path
import ctypes as C,ctypes.wintypes as W,json,os,subprocess,time,uuid
from PIL import Image
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/recovery-test';OUT.mkdir(parents=True,exist_ok=True)
BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/debug')))
U=C.WinDLL('user32',use_last_error=True);G=C.WinDLL('gdi32',use_last_error=True)
K=C.WinDLL('kernel32',use_last_error=True)
# Match the application's DPI context for physical window geometry. Larger QA
# surfaces are rendered to an owned DIB because Windows can fit popups to the monitor.
U.SetThreadDpiAwarenessContext.argtypes=[W.HANDLE]
U.SetThreadDpiAwarenessContext.restype=W.HANDLE
U.SetThreadDpiAwarenessContext(C.c_void_p(-4))
CB=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
U.EnumWindows.argtypes=[CB,W.LPARAM];U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
U.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
U.GetClassNameW.argtypes=[W.HWND,W.LPWSTR,C.c_int];U.IsWindowVisible.argtypes=[W.HWND]
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
U.GetClientRect.argtypes=[W.HWND,C.POINTER(W.RECT)]
U.GetDC.argtypes=[W.HWND];U.GetDC.restype=W.HDC;U.ReleaseDC.argtypes=[W.HWND,W.HDC]
U.PrintWindow.argtypes=[W.HWND,W.HDC,W.UINT]
U.SendMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
U.SendMessageW.restype=W.LPARAM
G.CreateCompatibleDC.argtypes=[W.HDC];G.CreateCompatibleDC.restype=W.HDC
G.CreateCompatibleBitmap.argtypes=[W.HDC,C.c_int,C.c_int];G.CreateCompatibleBitmap.restype=W.HBITMAP
G.SelectObject.argtypes=[W.HDC,W.HANDLE];G.SelectObject.restype=W.HANDLE
G.GetDIBits.argtypes=[W.HDC,W.HBITMAP,W.UINT,W.UINT,C.c_void_p,C.c_void_p,W.UINT]
G.DeleteObject.argtypes=[W.HANDLE];G.DeleteDC.argtypes=[W.HDC]
K.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD];K.OpenProcess.restype=W.HANDLE
K.GetExitCodeProcess.argtypes=[W.HANDLE,C.POINTER(W.DWORD)];K.CloseHandle.argtypes=[W.HANDLE]
K.TerminateProcess.argtypes=[W.HANDLE,W.UINT]
K.QueryFullProcessImageNameW.argtypes=[W.HANDLE,W.DWORD,W.LPWSTR,C.POINTER(W.DWORD)]
K.GetProcessTimes.argtypes=[W.HANDLE,C.c_void_p,C.c_void_p,C.c_void_p,C.c_void_p]

def wait(fn,timeout=12):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        v=fn()
        if v:return v
        time.sleep(.025)
    raise AssertionError('Timed out: '+str(fn))
def window(pid,visible=True):
    found=[]
    @CB
    def visit(hwnd,_):
        p=W.DWORD();U.GetWindowThreadProcessId(hwnd,C.byref(p));s=C.create_unicode_buffer(256);U.GetClassNameW(hwnd,s,256)
        if p.value==pid and s.value=='Vitrine.Recovery' and (not visible or U.IsWindowVisible(hwnd)):found.append(hwnd)
        return True
    U.EnumWindows(visit,0);return next(iter(found),None)
def dashboard(pid):
    found=[]
    @CB
    def visit(hwnd,_):
        p=W.DWORD();U.GetWindowThreadProcessId(hwnd,C.byref(p));s=C.create_unicode_buffer(256)
        U.GetWindowTextW(hwnd,s,256)
        if p.value==pid and s.value=='Tungsten':found.append(hwnd)
        return True
    U.EnumWindows(visit,0);return next(iter(found),None)
def action(hwnd,code):
    assert U.PostMessageW(hwnd,0x8000+20,code,0)
    time.sleep(.12)
CAPTURES={}
def capture(hwnd,name,size=None):
    if size:
        pid=W.DWORD();U.GetWindowThreadProcessId(hwnd,C.byref(pid));path=CAPTURES[pid.value]
        path.unlink(missing_ok=True);U.PostMessageW(hwnd,0x8000+21,0,0);wait(path.exists)
        with Image.open(path) as source:image=source.copy()
        assert image.size==size and image.getextrema()[0][1]>100
        image.save(OUT/(name+'.png'));image.thumbnail((1920,1080));image.save(OUT/(name+'-preview.png'))
        return
    r=W.RECT();U.GetClientRect(hwnd,C.byref(r));w,h=size or (r.right,r.bottom)
    dc=U.GetDC(hwnd);mem=G.CreateCompatibleDC(dc);bitmap=G.CreateCompatibleBitmap(dc,w,h);old=G.SelectObject(mem,bitmap)
    try:
        # BITMAPINFOHEADER plus unused color entry.
        import struct
        info=C.create_string_buffer(struct.pack('<IiiHHIIiiII',40,w,-h,1,32,0,w*h*4,0,0,0,0)+b'\0'*4)
        bits=C.create_string_buffer(w*h*4)
        # Visibility precedes the first DWM commit. Wait for actual nonempty pixels,
        # never accept a successful PrintWindow call as evidence of a rendered UI.
        for _ in range(40):
            assert U.PrintWindow(hwnd,mem,2)
            assert G.GetDIBits(mem,bitmap,0,h,bits,info,0)==h
            image=Image.frombuffer('RGB',(w,h),bits.raw,'raw','BGRX',0,1)
            if image.getextrema()[0][1]>100:break
            time.sleep(.025)
        assert image.getextrema()[0][1]>100, 'Empty capture'
        image.save(OUT/(name+'.png'))
        image.thumbnail((1920,1080));image.save(OUT/(name+'-preview.png'))
    finally:G.SelectObject(mem,old);G.DeleteObject(bitmap);G.DeleteDC(mem);U.ReleaseDC(hwnd,dc)
def cpu(pid):
    h=K.OpenProcess(0x1000,False,pid);a,b,k,u=[C.c_ulonglong() for _ in range(4)]
    try:assert K.GetProcessTimes(h,C.byref(a),C.byref(b),C.byref(k),C.byref(u));return (k.value+u.value)/1e7
    finally:K.CloseHandle(h)
def alive(pid):
    h=K.OpenProcess(0x1000,False,pid)
    if not h:return False
    try:
        code=W.DWORD();return bool(K.GetExitCodeProcess(h,C.byref(code))) and code.value==259
    finally:K.CloseHandle(h)
def stop_fixture(pid):
    handle=K.OpenProcess(0x1001,False,pid)
    if not handle:return
    try:
        path=C.create_unicode_buffer(32768);length=W.DWORD(32768)
        if K.QueryFullProcessImageNameW(handle,0,path,C.byref(length)) and Path(path.value).resolve()==(OUT/'RecoveryFixture.exe').resolve():
            K.TerminateProcess(handle,0)
    finally:K.CloseHandle(handle)
def records(data):
    try:return [json.loads(line) for line in (data/'Vitrine/recovery.jsonl').read_text().splitlines(keepends=True) if line.endswith('\n')]
    except FileNotFoundError:return []
def has(data,event):return any(r['event']==event for r in records(data))
def spawn(name,mode=None,extra=()):
    data=OUT/(name+'-'+uuid.uuid4().hex[:8]);data.mkdir()
    args=[str(BIN/'vitrine_shell.exe'),'--test','--test-capture-file',str(data/'surface.bmp'),*(() if '--test-startup-ms' in extra else ('--test-startup-ms','500')),*(() if '--test-hang-ms' in extra else ('--test-hang-ms','500')),*extra]
    if mode:args+=['--test-child',str(OUT/'RecoveryFixture.exe'),'--',mode]
    with (data/'stdout.log').open('w',encoding='utf-8') as log:
        p=subprocess.Popen(args,cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(data)),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
    CAPTURES[p.pid]=data/'surface.bmp'
    return p,data
def close(p):
    if p.poll() is None:
        hwnd=window(p.pid,False)
        if hwnd:U.PostMessageW(hwnd,0x10,0,0)
        try:p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            p.terminate();p.wait();raise AssertionError('Supervisor did not handle WM_CLOSE')

def main():
    subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe','/r:System.Windows.Forms.dll',
        '/out:'+str(OUT/'RecoveryFixture.exe'),str(ROOT/'scripts/recovery-fixture.cs')],check=True)
    report={}
    p,data=spawn('normal','normal')
    try:
        assert p.wait(timeout=10)==0;assert len([r for r in records(data) if r['event']=='launch'])==1
        report['normal_exit_no_restart']=True
    finally:close(p)
    p,data=spawn('crash','crash',('--ui-size','3840x2160'))
    try:
        wait(lambda:has(data,'recovery-crash-loop'));hwnd=wait(lambda:window(p.pid))
        assert len([r for r in records(data) if r['event']=='launch'])==3
        capture(hwnd,'recovery-4k',(3840,2160));assert Image.open(OUT/'recovery-4k.png').size==(3840,2160);report['bounded_crash_retries_and_4k_recovery']=True
        # Controller consumer diagnostics action, report action, then back.
        for code in (3,3,0):U.PostMessageW(hwnd,0x8000+20,code,0)
        time.sleep(.15);action(hwnd,0)
        path=data/'Vitrine/diagnostico-recuperacao.json';wait(path.exists)
        document=json.loads(path.read_text());assert document['reason']=='ABERTURA INTERROMPIDA'
        capture(hwnd,'diagnostics-4k',(3840,2160));action(hwnd,1);report['controller_diagnostics_and_export']=True
        action(hwnd,3);action(hwnd,0)
        wait(lambda:has(data,'launch-safe'));wait(lambda:len([r for r in records(data) if r['event']=='recovery-crash-loop'])==2)
        assert len([r for r in records(data) if r['event'] in ('launch','launch-safe')])==4
        assert '--safe-graphics' in (data/'Vitrine/fixture.txt').read_text()
        report['manual_safe_attempt_does_not_reset_crash_budget']=True
        for attempt in range(6):
            hwnd=wait(lambda:window(p.pid));action(hwnd,0)
            wait(lambda:len([e for e in records(data) if e['event']=='recovery-crash-loop'])==attempt+3)
            assert p.poll() is None
        report['native_input_reader_reopened_six_times']=True
        # Reopening the app activates the owner, not another dashboard.
        second=subprocess.Popen([str(BIN/'vitrine_shell.exe'),'--test','--recovery'],env=dict(os.environ,LOCALAPPDATA=str(data)),creationflags=0x08000000)
        assert second.wait(timeout=5)==0
        assert len([r for r in records(data) if r['event']=='supervisor-start'])==1
        report['one_supervisor_per_profile']=True
        before=cpu(p.pid);time.sleep(3);report['recovery_idle_cpu_percent_one_core']=round((cpu(p.pid)-before)/3*100,4)
        action(hwnd,3);action(hwnd,3);action(hwnd,3);action(hwnd,0)
        assert p.poll() is None;capture(hwnd,'exit-confirmation-4k',(3840,2160));action(hwnd,1);assert p.poll() is None
        action(hwnd,3);action(hwnd,3);action(hwnd,3);action(hwnd,0);action(hwnd,0)
        assert p.wait(timeout=5)==0;report['controller_exit_confirmation_and_cancel']=True
    finally:close(p)
    for mode in ('startup','hang-game'):
        p,data=spawn(mode,mode)
        game=None
        try:
            wait(lambda:has(data,'recovery-timeout'));hwnd=wait(lambda:window(p.pid))
            original=next(r['pid'] for r in records(data) if r['event']=='launch')
            assert alive(original);report[mode+'_timeout_does_not_kill_without_action']=True
            if mode=='hang-game':game=int((data/'Vitrine/game.pid').read_text());assert alive(game)
            action(hwnd,0)
            wait(lambda:has(data,'child-terminated'));wait(lambda:len([r for r in records(data) if r['event']=='launch'])==2)
            assert not alive(original)
            if game:assert alive(game);report['restart_preserves_game_process']=True
        finally:
            close(p)
            # Exact fake-game PIDs recorded by our disposable child, never a name scan.
            game_file=data/'Vitrine/game.pid'
            fake_games=set([game] if game else [])
            if game_file.exists():fake_games.add(int(game_file.read_text()))
            for pid in fake_games:
                if alive(pid):stop_fixture(pid)
            for entry in records(data):
                if entry['event'] in ('launch','launch-safe'):stop_fixture(entry['pid'])
    p,data=spawn('playstation',extra=('--recovery','--controller-icons','playstation','--ui-size','1280x720'))
    try:
        hwnd=wait(lambda:window(p.pid));capture(hwnd,'recovery-playstation-720p',(1280,720));assert Image.open(OUT/'recovery-playstation-720p.png').size==(1280,720)
        report['playstation_originals_and_720p_layout']=True
    finally:close(p)
    p,data=spawn('missing',extra=('--test-child',str(OUT/'does-not-exist.exe')))
    try:
        wait(lambda:has(data,'spawn-error'));assert window(p.pid)
        report['missing_dashboard_opens_recovery']=True
    finally:close(p)
    p,data=spawn('healthy','healthy',('--test-hang-ms','1000'))
    try:
        wait(lambda:has(data,'ready'));before=cpu(p.pid);time.sleep(1)
        report['supervisor_idle_cpu_percent_one_core']=round((cpu(p.pid)-before)*100,4)
        assert p.wait(timeout=8)==0 and not has(data,'recovery-timeout')
        report['heartbeat_survives_no_rendering']=True
    finally:close(p)
    p,data=spawn('settings',extra=('--test-startup-ms','30000','--test-hang-ms','15000','--','--settings','--secao','7','--games','0'))
    try:
        wait(lambda:has(data,'ready'));pid=next(r['pid'] for r in records(data) if r['event']=='ready')
        main=wait(lambda:dashboard(pid))
        owner=window(p.pid,False);U.PostMessageW(owner,0x11,0,0);U.PostMessageW(owner,0x16,0,0);time.sleep(.2)
        assert p.poll() is None and alive(pid);report['cancelled_windows_shutdown_preserves_session']=True
        U.PostMessageW(main,0x100,0x0d,0)
        wait(lambda:has(data,'recovery-manual'));hwnd=wait(lambda:window(p.pid));assert alive(pid)
        action(hwnd,1);wait(lambda:not window(p.pid));assert alive(pid)
        U.PostMessageW(main,0x100,0x0d,0);wait(lambda:window(p.pid));assert alive(pid)
        report['settings_recovery_button_and_back_preserve_dashboard']=True
    finally:close(p)
    # Actual DX12 dashboard handshake, normal exit and WARP safe path.
    for safe in (False,True):
        p,data=spawn('dx12-safe' if safe else 'dx12',extra=('--test-startup-ms','30000','--test-hang-ms','15000','--','--games','0','--idle','2',*(['--safe-graphics'] if safe else [])))
        try:
            assert p.wait(timeout=50)==0
            assert has(data,'ready') and not has(data,'recovery-timeout')
            report['real_dx12_warp_handshake' if safe else 'real_dx12_handshake']=True
        finally:close(p)
    (OUT/'result.json').write_text(json.dumps(report,indent=2))
    print(json.dumps(report,indent=2))

if __name__=='__main__':main()
