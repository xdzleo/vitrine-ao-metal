"""Crash/reopen the dashboard, keeping only a disposable owned game alive.
Isolated profile. Also reject a checkpoint with the wrong process creation time.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, subprocess, os, time, json
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/session-recovery'/str(time.time_ns());OUT.mkdir(parents=True)
U=C.WinDLL('user32',use_last_error=True)
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
U.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def windows():
    found=[]
    @CALL
    def visit(h,_):
        p=W.DWORD();s=C.create_unicode_buffer(256);U.GetWindowThreadProcessId(h,C.byref(p));U.GetWindowTextW(h,s,256)
        found.append((h,p.value,s.value));return True
    U.EnumWindows(visit,0);return found
def wait(fn,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if value:=fn():return value
        time.sleep(.03)
    raise AssertionError('Timeout')
def read(path):
    try:return json.loads(path.read_text(encoding='utf-8'))
    except (OSError,json.JSONDecodeError):return {}
binary=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/debug')))/'vitrine.exe'
fixture=ROOT/'artifacts/session-smoke/GameA.exe';assert fixture.exists()
profile=OUT/'profile';journal=profile/'Vitrine/session.json'
apps=[];logs=[];game=None;report={}
def launch(first=False):
    folder=OUT/f'run-{len(apps)}';folder.mkdir()
    log=(folder/'app.log').open('w',encoding='utf-8');logs.append(log)
    argv=[str(binary),'--console-test','--console-test-dir',str(folder),'--ui-size','1280x720']
    if first:argv+=['--session-test-first',str(fixture)]
    app=subprocess.Popen(argv,cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(profile)),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000);apps.append(app)
    hwnd=wait(lambda:next((h for h,p,t in windows() if p==app.pid and t=='Tungsten'),None))
    return app,hwnd,folder/'state.json'
try:
    app,hwnd,state=launch(True)
    game=wait(lambda:next((v for v in windows() if v[2]=='Vitrine Fixture GameA'),None))
    checkpoint=wait(lambda:read(journal).get('active'))
    assert any(p['pid']==game[1] for p in checkpoint['processes'])
    time.sleep(2)
    app.terminate();app.wait(timeout=5)
    assert any(p==game[1] for _,p,_ in windows());report['dashboard_crash_preserves_game']=True
    app,hwnd,state=launch()
    wait(lambda:read(state).get('running_game')=='Teste de sessao 1')
    assert read(state)['page']=='Home';report['reattached_without_relaunch']=True
    U.PostMessageW(hwnd,0x800a,0,0);wait(lambda:read(state).get('page')=='Quick')
    assert sum(t=='Vitrine Fixture GameA' for _,_,t in windows())==1
    app.terminate();app.wait(timeout=5)
    data=read(journal)
    for p in data['active']['processes']:p['created']+=1
    journal.write_text(json.dumps(data),encoding='utf-8')
    app,hwnd,state=launch();wait(lambda:read(state).get('page')=='Home')
    wait(lambda:read(journal).get('active') is None)
    assert read(state)['running_game']=='' and any(p==game[1] for _,p,_ in windows())
    report['wrong_creation_time_rejected_without_touching_game']=True
    U.PostMessageW(hwnd,0x10,0,0);app.wait(timeout=8)
    data=read(journal);played=data['history'][str(fixture)]
    assert played['seconds']>=2 and played['sessions']==1 and played['last_played']>0
    report['history_persisted_without_duplicate_session']=True
finally:
    if game and any(p==game[1] for _,p,_ in windows()):U.PostMessageW(game[0],0x10,0,0)
    for app in apps:
        if app.poll() is None:app.terminate();app.wait(timeout=5)
    for log in logs:log.close()
    (OUT/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
print(json.dumps({'output':str(OUT),'checks':report},indent=2))
