"""Preview the already-active mode, then cancel and let the watchdog expire.
Never requests a different resolution/Hz or persists a display mode.
"""
from pathlib import Path
import subprocess,ctypes as C,ctypes.wintypes as W,time,os,json
ROOT=Path(__file__).resolve().parents[1];OUT=ROOT/'artifacts/display-preview'/str(time.time_ns());OUT.mkdir(parents=True)
U=C.WinDLL('user32');U.FindWindowW.argtypes=[W.LPCWSTR,W.LPCWSTR];U.FindWindowW.restype=W.HWND;U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
probe=lambda:json.loads(subprocess.check_output([str(ROOT/'target/debug/vitrine.exe'),'--system-probe'],text=True))['current_display']
mode=probe();report={}
for test in ('cancel','timeout'):
    profile=OUT/test;log=(OUT/f'{test}.log').open('w')
    app=subprocess.Popen([str(ROOT/'target/debug/vitrine_shell.exe'),'--display-preview',str(mode['width']),str(mode['height']),str(mode['hz'])],
        env=dict(os.environ,LOCALAPPDATA=str(profile)),stdout=log,stderr=log,creationflags=0x08000000)
    try:
        end=time.monotonic()+10;h=None
        while time.monotonic()<end:
            h=U.FindWindowW('Vitrine.DisplayConfirm',None)
            if h and (profile/'Vitrine/display-pending.json').exists():break
            time.sleep(.03)
        assert h and (profile/'Vitrine/display-pending.json').exists()
        start=time.monotonic()
        if test=='cancel':U.PostMessageW(h,0x100,0x0D,0)
        app.wait(timeout=18);assert app.returncode==2
        assert not (profile/'Vitrine/display-pending.json').exists()
        assert probe()==mode
        report[test]={'restored':True,'seconds':round(time.monotonic()-start,2)}
    finally:
        if app.poll() is None:app.terminate();app.wait(timeout=5)
        log.close()
(OUT/'result.json').write_text(json.dumps(report,indent=2));print(json.dumps({'output':str(OUT),'checks':report},indent=2))
