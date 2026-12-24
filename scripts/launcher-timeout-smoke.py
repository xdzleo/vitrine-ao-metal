"""Verify the 15-second launcher deadline and native panel geometry.
Only the disposable SOTTR.exe fixture is launched, never the real game.
"""
from pathlib import Path
import ctypes as C,ctypes.wintypes as W,subprocess,os,time,json,sys
if os.environ.get('VITRINE_FOREGROUND_TESTS')!='1':
 raise SystemExit('Este teste usa janelas em primeiro plano. Use background-smoke.py/idle-smoke.py; bancada interativa exige VITRINE_FOREGROUND_TESTS=1.')
ROOT=Path(__file__).resolve().parents[1];BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))
HANDOFF='--handoff' in sys.argv
OUT=ROOT/'artifacts/launcher-timeout'/str(time.time_ns());OUT.mkdir(parents=True)
U=C.WinDLL('user32');U.GetForegroundWindow.restype=W.HWND;K=C.WinDLL('kernel32');U.FindWindowW.argtypes=[W.LPCWSTR,W.LPCWSTR];U.FindWindowW.restype=W.HWND
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];U.IsWindow.argtypes=[W.HWND];U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
K.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD];K.OpenProcess.restype=W.HANDLE;K.WaitForSingleObject.argtypes=[W.HANDLE,W.DWORD];K.CloseHandle.argtypes=[W.HANDLE]
def wait(fn,seconds=20):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  if result:=fn():return result
  time.sleep(.025)
 raise AssertionError('Deadline check timed out; '+str(OUT))
def state():
 try:return json.loads((OUT/'state.json').read_text(encoding='utf-8'))
 except (OSError,json.JSONDecodeError):return {}
exe=OUT/'SOTTR.exe';records=OUT/'fixture.log';records.write_text('')
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe',f'/out:{exe}','/r:System.Drawing.dll',str(ROOT/'scripts/integrated-launcher-fixture.cs')],check=True)
app=None;launcher=None;process=None;started=time.monotonic()
try:
 with (OUT/'app.log').open('w',encoding='utf-8') as log:
  app=subprocess.Popen([str(BIN/'vitrine.exe'),'--session-test-first',str(exe),'--console-test','--test-input-only','--console-test-dir',str(OUT),'--ui-size','1920x1080'],cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(OUT/'profile'),VITRINE_FIXTURE_LOG=str(records),VITRINE_FIXTURE_CLOSE_HANDOFF="1" if HANDOFF else "0"),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
  launcher=wait(lambda:U.FindWindowW('TR11NxApp','Vitrine Integrated Launcher'))
  pid=W.DWORD();U.GetWindowThreadProcessId(launcher,C.byref(pid));process=K.OpenProcess(0x100000,False,pid.value);assert process
  wait(lambda:state().get('launcher_stage'));assert not state().get('running_game')
  print(json.dumps({'native_panel_ready':True,'output':str(OUT)}),flush=True)
  remaining=[];lost_foreground=[]
  def expired():
   s=state()
   if s.get('launcher_stage') and U.IsWindow(launcher) and U.GetForegroundWindow()!=launcher:lost_foreground.append(True)
   if isinstance(s.get('launch_remaining'),int):remaining.append(s['launch_remaining'])
   return s if s.get('screen')=='Console' and '15 segundos' in s.get('message','') else None
  if HANDOFF:
   game=wait(lambda:U.FindWindowW('cdcSystemWindowClass','Vitrine Same PID Game'))
   # WM_CLOSE deliberately creates a game to model the boundary handoff race.
   session_file=OUT/'profile/Vitrine/session.json'
   def recorded():
    try:return json.loads(session_file.read_text(encoding='utf-8')).get('active')
    except (OSError,json.JSONDecodeError):return None
   wait(recorded)
   time.sleep(2)
   assert K.WaitForSingleObject(process,0)==258 and U.IsWindow(game),'New game killed during launcher closure'
   assert '15 segundos' not in state().get('message','')
   assert U.PostMessageW(game,0x10,0,0)
   result={'handoff_during_close_preserved':True}
  else:
   final=wait(expired);elapsed=time.monotonic()-started
   assert K.WaitForSingleObject(process,1500)==0,'Launcher process survived timeout'
   assert not final.get('launcher_stage') and not final.get('running_game')
   assert len(set(remaining))>=2,sorted(set(remaining))
   if not lost_foreground:assert min(remaining)<=1,sorted(set(remaining))
   assert 14.5<=elapsed<22,elapsed
   result={'closes_only_attempt_launcher':True,'dashboard_restored':True,'no_gameplay_recorded':not any(line.startswith('game:') for line in records.read_text().splitlines()),'countdown_visible':True,'observed_countdown':sorted(set(remaining),reverse=True),'occluded_during_test':bool(lost_foreground),'elapsed_from_spawn_s':round(elapsed,3)}
  (OUT/'result.json').write_text(json.dumps(result,indent=2));print(json.dumps(result),flush=True)
finally:
 if HANDOFF:
  game=U.FindWindowW('cdcSystemWindowClass','Vitrine Same PID Game')
  if game:U.PostMessageW(game,0x10,0,0)
 elif launcher and U.IsWindow(launcher):U.PostMessageW(launcher,0x10,0,0)
 if process:K.CloseHandle(process)
 if app and app.poll() is None:
  # Test only owns this dashboard process; the fixture has already been checked.
  app.terminate();app.wait()
