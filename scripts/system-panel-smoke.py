"""Controller-handler UI routes with fixture hardware and an isolated profile.
Native read-only probes are performed separately; no host network/disk change.
"""
from pathlib import Path
import ctypes as C,ctypes.wintypes as W,subprocess,os,time,json,argparse
from PIL import Image
ROOT=Path(__file__).resolve().parents[1]
BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/debug')))
U=C.WinDLL('user32',use_last_error=True);U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)];U.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def wait(fn,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if value:=fn():return value
        time.sleep(.025)
    raise AssertionError('System UI transition timed out')
def window(pid):
    found=[]
    @CALL
    def visit(h,_):
        p=W.DWORD();t=C.create_unicode_buffer(256);U.GetWindowThreadProcessId(h,C.byref(p));U.GetWindowTextW(h,t,256)
        if p.value==pid and t.value=='Tungsten':found.append(h)
        return True
    U.EnumWindows(visit,0);return next(iter(found),None)
parser=argparse.ArgumentParser();parser.add_argument('--size',default='3840x2160');a=parser.parse_args()
out=ROOT/'artifacts/system-panel'/str(time.time_ns());out.mkdir(parents=True)
log=(out/'app.log').open('w',encoding='utf-8')
app=subprocess.Popen([str(BIN/'vitrine.exe'),'--system-panel','0','--console-test','--console-test-dir',str(out),'--ui-size',a.size],cwd=ROOT,
    env=dict(os.environ,LOCALAPPDATA=str(out/'profile')),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
def state():
    try:return json.loads((out/'state.json').read_text(encoding='utf-8'))
    except (OSError,json.JSONDecodeError):return {}
def check(**values):return wait(lambda:(s if all(s.get(k)==v for k,v in values.items()) else None) if (s:=state()) else None)
report={}
try:
    h=wait(lambda:window(app.pid));check(screen='SystemPanel',system_page='Display',system_busy=False,system_rows=1)
    def send(code,**values):
        frame=state().get('frame',0);U.PostMessageW(h,0x1c,1,0);U.PostMessageW(h,0x800c,code,0);wait(lambda:state().get('frame',0)>frame)
        if values:check(**values)
    def capture(n):
        path=out/f'capture-{n}.bmp';w,height=map(int,a.size.split('x'));U.PostMessageW(h,0x801f,n,0)
        wait(lambda:path.exists() and path.stat().st_size>=54+w*height*4)
        with Image.open(path) as image:image.resize((1920,round(height*1920/w))).save(out/f'capture-{n}.png')
    capture(1);send(0);check(system_busy=False);report['display_returns_after_fixture_preview']=True
    send(9,system_page='Network',system_busy=False);send(0,keyboard=True);capture(2)
    send(1,keyboard=False);report['wifi_password_keyboard_and_cancel']=True
    send(9,system_page='Storage',system_busy=False);capture(3);send(0)
    # Folder selection may create only files under this test profile.
    target=str(out/'profile/Vitrine/TestGames')
    wait(lambda:any(target in p.read_text(encoding='utf-8',errors='ignore') for p in (out/'profile/Vitrine').rglob('*.txt')))
    report['download_destination_saved']=True
    send(9,system_page='Boot',system_busy=False);send(0,system_confirm=True,system_approve=False)
    send(0,system_confirm=None);report['boot_defaults_to_cancel']=True
    send(0,system_confirm=True);send(9,system_approve=True);send(0);check(system_busy=False)
    assert not (out/'profile/Vitrine/console-boot.json').exists();report['boot_fixture_preserves_host']=True
    send(9,system_page='Updates',system_busy=False);check(system_rows=6);capture(4)
    send(0);check(system_busy=False);report['update_check_button']=True
    send(7);send(0,keyboard=True);capture(5);send(1,keyboard=False)
    report['github_token_keyboard_cancel']=True
    send(7);send(0);check(system_busy=False);report['update_download_button']=True
    send(7);send(0,update_confirm=True,system_approve=False);capture(6)
    send(0,update_confirm=False);report['update_apply_defaults_cancel']=True
    send(0,update_confirm=True);send(9,system_approve=True);send(0,update_confirm=False);check(system_busy=False)
    report['update_apply_fixture_preserves_installation']=True
    send(7);send(0,update_confirm=True,system_approve=False);send(1,update_confirm=False)
    report['update_rollback_cancel']=True
    send(7);send(0);check(system_busy=False);report['update_forget_button']=True
    send(9,system_page='Audio',system_busy=False);check(system_rows=3);capture(7)
    send(7);send(0);check(system_busy=False,system_selected=1);capture(8)
    report['audio_output_selection_fixture']=True
    send(1,screen='Settings');report['back_to_settings']=True
    U.PostMessageW(h,0x10,0,0);app.wait(timeout=8);assert app.returncode==0
finally:
    if app.poll() is None:app.terminate();app.wait(timeout=5)
    log.close();(out/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
print(json.dumps({'output':str(out),'checks':report},indent=2))
