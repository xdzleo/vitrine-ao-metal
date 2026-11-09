"""Full DX12 assistant -> controller intents -> actual WinForms effects."""
from pathlib import Path
import importlib.util,subprocess,time,os,json,ctypes as c,ctypes.wintypes as w
if os.environ.get('VITRINE_FOREGROUND_TESTS')!='1':
 raise SystemExit('Este teste usa janelas em primeiro plano. Use background-smoke.py/idle-smoke.py; bancada interativa exige VITRINE_FOREGROUND_TESTS=1.')
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('fixture',ROOT/'scripts/bridge-smoke.py');f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
OUT=f.OUT;user=f.user
user.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
user.GetForegroundWindow.restype=w.HWND
user.SetForegroundWindow.argtypes=[w.HWND]
user.IsIconic.argtypes=[w.HWND]
user.GetCursorPos.argtypes=[c.POINTER(w.POINT)]
user.SetCursorPos.argtypes=[c.c_int,c.c_int]
user.GetWindowRect.argtypes=[w.HWND,c.POINTER(w.RECT)]
user.IsWindowVisible.argtypes=[w.HWND]
user.GetAncestor.argtypes=[w.HWND,w.UINT];user.GetAncestor.restype=w.HWND
def foreground():return user.GetAncestor(user.GetForegroundWindow(),2)
CALLBACK=c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
user.EnumWindows.argtypes=[CALLBACK,w.LPARAM]
user.EnumChildWindows.argtypes=[w.HWND,CALLBACK,w.LPARAM]
user.GetWindowTextW.argtypes=[w.HWND,w.LPWSTR,c.c_int]
class GUI(c.Structure):
    _fields_=[('size',w.DWORD),('flags',w.DWORD)]+[(n,w.HWND) for n in ['active','focus','capture','menu','move','caret']]+[('rect',w.RECT)]
user.GetGUIThreadInfo.argtypes=[w.DWORD,c.POINTER(GUI)]
def focused():
    info=GUI();info.size=c.sizeof(info)
    thread=user.GetWindowThreadProcessId(user.GetForegroundWindow(),None)
    assert user.GetGUIThreadInfo(thread,c.byref(info))
    return info.focus
def named_child(parent,title):
    found=[]
    @CALLBACK
    def visit(hwnd,_):
        text=c.create_unicode_buffer(128);user.GetWindowTextW(hwnd,text,128)
        if text.value==title:found.append(hwnd)
        return True
    user.EnumChildWindows(parent,visit,0)
    return found[0]
def app_window(pid):
    found=[]
    @CALLBACK
    def visit(hwnd,_):
        owner=w.DWORD();user.GetWindowThreadProcessId(hwnd,c.byref(owner))
        text=c.create_unicode_buffer(128);user.GetWindowTextW(hwnd,text,128)
        if owner.value==pid and text.value=='Tungsten':found.append(hwnd)
        return True
    user.EnumWindows(visit,0)
    return next((h for h in found if user.IsWindowVisible(h)),None)
def wait(test,timeout=6):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        value=test()
        if value:return value
        time.sleep(.025)
    raise AssertionError('UI transition timed out; foreground='+str(foreground())+'; expected='+str([(n,v.cell_contents) for n,v in zip(test.__code__.co_freevars,test.__closure__ or ()) if isinstance(v.cell_contents,int)]))
def main():
    exe=OUT/'REDlauncher.exe';(OUT/'BridgeGame.exe').write_bytes(exe.read_bytes())
    actions=OUT/'ui-actions.txt';actions.write_text('')
    fixture=f.medium_process(exe,[actions]);app=None;other=None;report={}
    log=(OUT/'ui.log').open('w',encoding='utf-8')
    def records():return actions.read_text()
    try:
        target=f.wait_window('Vitrine Launcher Fixture')
        app=subprocess.Popen([str(Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))/'vitrine.exe'),'--bridge-window',str(target),'--games','0','--console-test','--test-input-only','--ui-size','1920x1080'],
            env=dict(os.environ,LOCALAPPDATA=str(OUT/'ui-profile')),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
        window=wait(lambda:app_window(app.pid));wait(lambda:foreground()==window);time.sleep(.8)
        def press(code,data=0,delay=.20):
            (OUT/"ui-progress.json").write_text(json.dumps(report,indent=2))
            assert user.PostMessageW(window,0x8000+12,code,data);time.sleep(delay)
        press(0);wait(lambda:'play' in records());report['dx12_actions_invoke']=True
        press(7);press(0);wait(lambda:'checked:True' in records());report['controller_toggles']=True
        press(7);press(0);press(0);press(10);wait(lambda:'name:q' in records());report['on_screen_keyboard']=True
        # A child dialog replaces the projection; returning to the owner refreshes it.
        time.sleep(.2);press(7);press(7);press(0)
        dialog=wait(lambda:user.FindWindowW(None,'Opções do launcher'))
        wait(lambda:foreground()==window);time.sleep(.3)
        # WinForms holds its UIA Invoke call until ShowDialog returns. Exercise
        # the controller keyboard fallback while the new provider is blocked.
        press(4);wait(lambda:foreground()==dialog);press(0)
        wait(lambda:not user.FindWindowW(None,'Opções do launcher'));report['owned_modal_keyboard_fallback']=True
        wait(lambda:foreground()==window);time.sleep(.5)
        press(4);wait(lambda:foreground()==target)
        name_window=int(next(v.split(':')[1] for v in records().splitlines() if v.startswith('name-window:')))
        for _ in range(12):
            if focused()==name_window:break
            press(7)
        assert focused()==name_window
        press(3);wait(lambda:foreground()==window)
        press(9);press(9);press(9);press(0);press(10)
        # WinForms may restore the caret at either end, or select existing text.
        wait(lambda:any('name:'+v+'\n' in records() for v in ('r','qr','rq')));report['fallback_unicode_keyboard']=True
        press(3);wait(lambda:foreground()==window);press(1);time.sleep(.4)
        # Mouse movement uses the same gated control-intent path as the physical input queue.
        press(5);wait(lambda:foreground()==target and not user.IsIconic(window))
        rect=w.RECT();user.GetWindowRect(target,c.byref(rect));user.SetCursorPos(rect.left+150,rect.top+90)
        before=w.POINT();user.GetCursorPos(c.byref(before));press(11,32767,delay=.25);press(11,0)
        after=w.POINT();user.GetCursorPos(c.byref(after));assert after.x>before.x,(before.x,after.x)
        report['virtual_mouse_moves']=True
        button=named_child(target,'Jogar');button_rect=w.RECT();user.GetWindowRect(button,c.byref(button_rect))
        user.SetCursorPos((button_rect.left+button_rect.right)//2,(button_rect.top+button_rect.bottom)//2)
        played=records().count('play\n');press(0);wait(lambda:records().count('play\n')==played+1)
        report['virtual_mouse_clicks']=True
        user.SetCursorPos(0,0);press(0);assert foreground()==target;report['outside_click_rejected']=True
        # Focus loss must stop movement and suppress all synthetic clicks.
        other=f.medium_process(OUT/'BridgeGame.exe',[OUT/'unrelated-actions.txt','--game'])
        unrelated=f.wait_window('Bridge Test Game');wait(lambda:foreground()==unrelated)
        stopped=w.POINT();user.GetCursorPos(c.byref(stopped));press(11,32767);time.sleep(.2)
        pos=w.POINT();user.GetCursorPos(c.byref(pos));assert pos.x==stopped.x
        report['focus_loss_stops_mouse']=True
        # Guide leaves the bridge immediately; a later provider response cannot reopen it.
        user.PostMessageW(window,0x8000+10,0,0);time.sleep(.5)
        assert foreground()==window
        report['guide_returns_dashboard']=True
        user.PostMessageW(window,0x10,0,0);app.wait(timeout=8);assert app.returncode==0
        (OUT/'ui-result.json').write_text(json.dumps(report,indent=2));print(json.dumps(report))
    finally:
        if app and app.poll() is None:app.terminate();app.wait(timeout=5)
        if other:other.terminate();other.wait()
        fixture.terminate();fixture.wait();log.close()
if __name__=='__main__':main()
