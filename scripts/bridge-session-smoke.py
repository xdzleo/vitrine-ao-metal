"""Native launcher -> child game, and cancellation of a hung UIA provider."""
from pathlib import Path
import importlib.util, os, subprocess, json, time
if os.environ.get('VITRINE_FOREGROUND_TESTS')!='1':
 raise SystemExit('Este teste usa janelas em primeiro plano. Use background-smoke.py/idle-smoke.py; bancada interativa exige VITRINE_FOREGROUND_TESTS=1.')
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('ui',ROOT/'scripts/bridge-ui-smoke.py')
ui=importlib.util.module_from_spec(spec);spec.loader.exec_module(ui)
OUT=ui.OUT/('session-'+str(time.time_ns()));OUT.mkdir();user=ui.user
BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))
exe=OUT/'REDlauncher.exe'
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe',f'/out:{exe}',
    '/r:System.Windows.Forms.dll','/r:System.Drawing.dll',str(ROOT/'scripts/bridge-fixture.cs')],check=True)
(OUT/'BridgeGame.exe').write_bytes(exe.read_bytes())
report={}
def press(window,code):
    assert user.PostMessageW(window,0x8000+12,code,0);time.sleep(.15)
actions=OUT/'session-actions.txt';actions.write_text('')
with (OUT/'session.log').open('w',encoding='utf-8') as log:
    app=subprocess.Popen([str(BIN/'vitrine.exe'),'--session-test-first',str(exe),'--games','0','--console-test','--test-input-only','--console-test-dir',str(OUT)],
        env=dict(os.environ,LOCALAPPDATA=str(OUT/'session-profile'),VITRINE_FIXTURE_LOG=str(actions)),
        stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
    try:
        launcher=ui.f.wait_window('Vitrine Launcher Fixture')
        window=ui.wait(lambda:ui.app_window(app.pid))
        ui.wait(lambda:ui.foreground()==launcher and not user.IsIconic(window))
        def panel():
            try:return json.loads((OUT/'state.json').read_text(encoding='utf-8')).get('launcher_stage')
            except (OSError,json.JSONDecodeError):return False
        ui.wait(panel)
        report['launcher_wait_keeps_dashboard_responsive']=True
        button=ui.named_child(launcher,'Iniciar jogo de teste');rect=ui.w.RECT();user.GetWindowRect(button,ui.c.byref(rect))
        user.SetCursorPos((rect.left+rect.right)//2,(rect.top+rect.bottom)//2)
        press(window,0)
        game=ui.wait(lambda:user.FindWindowW(None,'Bridge Test Game'))
        ui.wait(lambda:user.IsIconic(window));report['child_game_owns_session']=True
        ui.wait(lambda:ui.foreground()==game)
        user.PostMessageW(window,0x8000+10,0,0);ui.wait(lambda:ui.foreground()==window)
        user.PostMessageW(window,0x8000+10,0,0);ui.wait(lambda:ui.foreground()==game)
        report['guide_resumes_child_game']=True
        user.PostMessageW(game,0x10,0,0);ui.wait(lambda:ui.foreground()==window,timeout=8)
        report['child_exit_returns_dashboard']=True
        user.PostMessageW(window,0x10,0,0);app.wait(timeout=8);assert app.returncode==0
    finally:
        for title in ['Bridge Test Game','Vitrine Launcher Fixture']:
            h=user.FindWindowW(None,title)
            if h:user.PostMessageW(h,0x10,0,0)
        if app.poll() is None:app.terminate();app.wait()

actions=OUT/'hung-actions.txt';actions.write_text('')
fixture=ui.f.medium_process(exe,[actions]);app=None
try:
    target=ui.f.wait_window('Vitrine Launcher Fixture')
    with (OUT/'hung.log').open('w',encoding='utf-8') as log:
        app=subprocess.Popen([str(BIN/'vitrine.exe'),'--bridge-window',str(target),'--games','0','--console-test','--test-input-only'],
            env=dict(os.environ,LOCALAPPDATA=str(OUT/'hung-profile')),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
        window=ui.wait(lambda:ui.app_window(app.pid))
        ui.wait(lambda:'rows=12 error= ' in (OUT/'hung.log').read_text(encoding='utf-8'))
        for _ in range(6):press(window,7)
        press(window,0);ui.wait(lambda:'slow' in actions.read_text())
        start=time.perf_counter();user.PostMessageW(window,0x8000+10,0,0)
        ui.wait(lambda:ui.foreground()==window)
        report['guide_cancels_hung_provider_ms']=round((time.perf_counter()-start)*1000,2)
        assert report['guide_cancels_hung_provider_ms']<1000
        press(window,9)
        ui.wait(lambda:'bridge input: screen=Console' in (OUT/'hung.log').read_text(encoding='utf-8'))
        time.sleep(3)
        assert actions.read_text().count('slow\n')==1 and ui.foreground()==window
        report['cancel_does_not_repeat_action']=True
        user.PostMessageW(window,0x10,0,0);app.wait(timeout=8);assert app.returncode==0
finally:
    if app and app.poll() is None:app.terminate();app.wait()
    fixture.terminate();fixture.wait()
(OUT/'session-result.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
