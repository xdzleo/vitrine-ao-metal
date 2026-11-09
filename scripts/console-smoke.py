"""Exercise console routes through the native input handler and DX12 captures.

Isolated profile; --console-test substitutes audio and power only. Real game
session transitions use the disposable fixture built by session-smoke.py.
No real game is launched or closed; no host power request is sent.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, subprocess, json, os, time, argparse
ROOT=Path(__file__).resolve().parents[1]
USER=C.WinDLL('user32',use_last_error=True)
USER.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
USER.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
USER.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
USER.GetForegroundWindow.restype=W.HWND
USER.IsIconic.argtypes=[W.HWND]
CALLBACK=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
USER.EnumWindows.argtypes=[CALLBACK,W.LPARAM]
def wait(check,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        value=check()
        if value:return value
        time.sleep(.02)
    raise AssertionError('Timed out waiting for console state')
def windows():
    result=[]
    @CALLBACK
    def visit(hwnd,_):
        pid=W.DWORD();text=C.create_unicode_buffer(256)
        USER.GetWindowThreadProcessId(hwnd,C.byref(pid));USER.GetWindowTextW(hwnd,text,256)
        result.append((hwnd,pid.value,text.value));return True
    USER.EnumWindows(visit,0);return result
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bin',type=Path,default=ROOT/'target/debug/vitrine.exe')
    parser.add_argument('--size',default='1280x720')
    parser.add_argument('--game',action='store_true')
    args=parser.parse_args()
    out=ROOT/'artifacts/console-smoke'/('game' if args.game else args.size)/str(time.time_ns());out.mkdir(parents=True)
    log=(out/'app.log').open('w',encoding='utf-8')
    argv=[str(args.bin),'--console-test','--console-test-dir',str(out),'--ui-size',args.size]
    fixture=ROOT/'artifacts/session-smoke/GameA.exe'
    if args.game:
        assert fixture.exists(),'Run session-smoke.py once to build the disposable game'
        argv+=['--session-test-first',str(fixture)]
    app=subprocess.Popen(argv,cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(out/'profile')),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
    report={};owned_game=None
    def state():
        try:return json.loads((out/'state.json').read_text(encoding='utf-8'))
        except (FileNotFoundError,json.JSONDecodeError):return {}
    def check(**wanted):
        return wait(lambda:(s if all(s.get(k)==v for k,v in wanted.items()) else None) if (s:=state()) else None)
    def send(code,**wanted):
        before=state().get('frame',0)
        USER.PostMessageW(hwnd,0x800c,code,0)
        wait(lambda:state().get('frame',0)>before)
        return check(**wanted) if wanted else state()
    def guide(**wanted):
        USER.PostMessageW(hwnd,0x800a,0,0)
        return check(**wanted) if wanted else None
    def capture(number):
        path=out/f'capture-{number}.bmp';USER.PostMessageW(hwnd,0x801f,number,0)
        wait(lambda:path.exists() and path.stat().st_size>54)
        from PIL import Image
        # Wait for the complete BMP, not just its newly-created header.
        w,h=map(int,args.size.split('x'))
        wait(lambda:path.stat().st_size>=54+w*h*4)
        with Image.open(path) as img:
            assert img.size==(w,h);img.resize((min(w,1920),round(h*min(w,1920)/w))).save(out/f'capture-{number}.png')
    try:
        hwnd=wait(lambda:next((h for h,p,t in windows() if p==app.pid and t=='Tungsten'),None))
        if args.game:
            owned_game=wait(lambda:next((v for v in windows() if v[2]=='Vitrine Fixture GameA'),None))
            wait(lambda:USER.IsIconic(hwnd))
            wait(lambda:USER.GetForegroundWindow()==owned_game[0])
            guide(screen='Console',page='Quick',running_game='Teste de sessao 1');capture(1)
            USER.PostMessageW(hwnd,0x800c,1,0);wait(lambda:USER.IsIconic(hwnd))
            report['back_resumes_game']=True
            guide(screen='Console',page='Quick')
            for n in range(5):send(7,selected=n+1)
            send(0,page='Confirm(CloseGame)',confirm_yes=False)
            send(1,page='Quick');assert any(p==owned_game[1] for _,p,_ in windows())
            report['cancel_preserves_game']=True
            for n in range(5):send(7,selected=n+1)
            send(0,page='Confirm(CloseGame)');send(9,confirm_yes=True);send(0)
            check(page='Home',running_game='');wait(lambda:not any(p==owned_game[1] for _,p,_ in windows()))
            report['confirmed_close_returns_home']=True
        else:
            check(screen='Console',page='Home');capture(1);report['default_home']=True
            send(0,screen='Library',source=0);send(1,screen='Console',page='Home')
            send(9,selected=1);send(0,screen='Library',source=3);report['catalogue_route']=True
            send(1,screen='Console',page='Home')
            for _ in range(2):send(9)
            send(0,screen='Downloads');send(1,screen='Library');send(1,screen='Console')
            report['downloads_route']=True
            for _ in range(3):send(9)
            send(0,screen='Settings',settings_section=5);report['apps_assistant_route']=True
            for _ in range(2):send(6)
            check(settings_section=3);send(9,settings_action=1);send(0,screen='Console',page='Quick',selected=2)
            send(9);check(volume=47);send(8);check(volume=42)
            send(0);check(mute=True);send(0);check(mute=False);capture(2)
            report['volume_and_mute']=True
            send(1,screen='Settings');guide(screen='Console',page='Quick')
            for n in range(6):send(7,selected=n+1)
            send(0,page='Power');send(0,page='Confirm(Shutdown)',confirm_yes=False);capture(3)
            send(0,page='Power');assert 'power TEST ONLY' not in (out/'app.log').read_text(encoding='utf-8')
            report['power_defaults_to_cancel']=True
            for i,label in enumerate(['Shutdown','Restart','Exit']):
                check(page='Power')
                for _ in range(i):send(7)
                send(0,page=f'Confirm({label})');send(9,confirm_yes=True);send(0)
                check(busy=False,confirm_yes=False,message='Teste: nenhuma alteração de energia foi executada.')
                send(1,page='Power')
            text=(out/'app.log').read_text(encoding='utf-8')
            assert text.count('console power TEST ONLY:')==3
            report['three_power_routes_only_simulated']=True
            send(1,page='Quick');send(7,selected=1);send(0,page='Home')
            if state()['home_count']:
                send(7,row=1);send(0,screen='Detail');report['hero_opens_details_without_launching']=True
                assert not state()['running_game']
        USER.PostMessageW(hwnd,0x10,0,0);app.wait(timeout=8);assert app.returncode==0
    finally:
        if not report:
            print(json.dumps({'last_state':state(),'foreground':int(USER.GetForegroundWindow() or 0),'owned_windows':[v for v in windows() if v[1]==app.pid or (owned_game and v[1]==owned_game[1])]}))
        if owned_game and any(p==owned_game[1] and t==owned_game[2] for _,p,t in windows()):USER.PostMessageW(owned_game[0],0x10,0,0)
        if app.poll() is None:app.terminate();app.wait(timeout=5)
        log.close()
        (out/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    print(json.dumps({'output':str(out),'checks':report},indent=2))
if __name__=='__main__':main()
