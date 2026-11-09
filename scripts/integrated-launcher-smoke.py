"""Controller routing through a custom launcher, native options and game in one PID.
Only disposable fixtures are controlled. Never opens a real game or account.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, subprocess, os, json, time, re
if os.environ.get('VITRINE_FOREGROUND_TESTS')!='1':
 raise SystemExit('Este teste usa janelas em primeiro plano. Use background-smoke.py/idle-smoke.py; bancada interativa exige VITRINE_FOREGROUND_TESTS=1.')
ROOT=Path(__file__).resolve().parents[1];BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))
OUT=ROOT/'artifacts/integrated-launcher'/str(time.time_ns());OUT.mkdir(parents=True)
U=C.WinDLL('user32',use_last_error=True)
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];U.FindWindowW.argtypes=[W.LPCWSTR,W.LPCWSTR];U.FindWindowW.restype=W.HWND
U.IsWindow.argtypes=[W.HWND];U.GetForegroundWindow.restype=W.HWND;U.IsIconic.argtypes=[W.HWND];U.SetCursorPos.argtypes=[C.c_int,C.c_int];U.ClientToScreen.argtypes=[W.HWND,C.POINTER(W.POINT)];U.GetCursorPos.argtypes=[C.POINTER(W.POINT)]
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)];U.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def wait(fn,seconds=12):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  if value:=fn():return value
  time.sleep(.025)
 raise AssertionError('Launcher transition timed out; see '+str(OUT/'app.log'))
def app_window(pid):
 found=[]
 @CALL
 def visit(h,_):
  p=W.DWORD();text=C.create_unicode_buffer(128);U.GetWindowThreadProcessId(h,C.byref(p));U.GetWindowTextW(h,text,128)
  if p.value==pid and text.value=='Tungsten':found.append(h)
  return True
 U.EnumWindows(visit,0);return next(iter(found),None)
exe=OUT/'SOTTR.exe';records=OUT/'fixture.log';records.write_text('')
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe',f'/out:{exe}','/r:System.Drawing.dll',str(ROOT/'scripts/integrated-launcher-fixture.cs')],check=True)
report={};app=None;launcher=None;game=None;started=time.monotonic()
try:
 with (OUT/'app.log').open('w',encoding='utf-8') as log:
  app=subprocess.Popen([str(BIN/'vitrine.exe'),'--session-test-first',str(exe),'--games','0','--console-test','--test-input-only','--console-test-dir',str(OUT),'--ui-size','1920x1080'],cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(OUT/'profile'),VITRINE_FIXTURE_LOG=str(records)),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
  launcher=wait(lambda:U.FindWindowW('TR11NxApp','Vitrine Integrated Launcher'));h=wait(lambda:app_window(app.pid))
  wait(lambda:not U.IsIconic(h) and U.GetForegroundWindow()==launcher)
  def state():
   try:return json.loads((OUT/'state.json').read_text(encoding='utf-8'))
   except (OSError,json.JSONDecodeError):return {}
  wait(lambda:state().get('launcher_stage'));assert not state().get('running_game'),'Launcher was reported as a running game';report['live_panel_keeps_dashboard_visible']=True
  assert U.PostMessageW(h,0x801f,1,0);wait(lambda:(OUT/'capture-1.bmp').exists())
  def press(code,value=0):assert U.PostMessageW(h,0x800c,code,value);time.sleep(.18)
  def point(x,y):
   p=W.POINT(x,y);assert U.ClientToScreen(launcher,C.byref(p));assert U.SetCursorPos(p.x,p.y)
  point(350,120);before=W.POINT();U.GetCursorPos(C.byref(before));press(11,32767);press(11,0);after=W.POINT();U.GetCursorPos(C.byref(after))
  assert after.x>before.x,'Automatic controller mouse did not move';report['auto_mouse_without_UIA']=True
  point(80,270);press(0);wait(lambda:'options\n' in records.read_text());wait(lambda:U.GetForegroundWindow()==U.FindWindowW('#32770','Vitrine Launcher Options'))
  wait(lambda:state().get('bridge_target')=='Vitrine Launcher Options' and state().get('launcher_stage'))
  assert not state().get('running_game'),'Options counted as gameplay'
  assert U.PostMessageW(h,0x801f,2,0);wait(lambda:(OUT/'capture-2.bmp').exists())
  # Record actual provider rows before acting; no assumptions about control order.
  import importlib.util
  spec=importlib.util.spec_from_file_location('fixture_helpers',ROOT/'scripts/bridge-smoke.py');helper_tools=importlib.util.module_from_spec(spec);spec.loader.exec_module(helper_tools)
  dialog=U.FindWindowW('#32770','Vitrine Launcher Options');assert dialog
  target=helper_tools.target(dialog,'Vitrine Launcher Options',exe)
  result=subprocess.run([str(BIN/'ui_bridge.exe')],input=json.dumps(dict(command='inspect',target=target))+'\n',text=True,encoding='utf-8',capture_output=True,creationflags=0x08000000,timeout=5,check=True)
  snapshot=json.loads(result.stdout);(OUT/'options-snapshot.json').write_text(json.dumps(snapshot,indent=2))
  print(json.dumps({'native_rows':[(r['name'],r['action']) for r in snapshot['rows']]}),flush=True)
  button=next(r for r in snapshot['rows'] if r['name']=='OK')
  U.GetDlgItem.argtypes=[W.HWND,C.c_int];U.GetDlgItem.restype=W.HWND
  U.GetWindowRect.argtypes=[W.HWND,C.POINTER(W.RECT)]
  control=U.GetDlgItem(dialog,int(button['automation_id']));assert control
  rectangle=W.RECT();assert U.GetWindowRect(control,C.byref(rectangle))
  assert U.SetCursorPos((rectangle.left+rectangle.right)//2,(rectangle.top+rectangle.bottom)//2)
  press(0)
  wait(lambda:'options-closed'  in records.read_text());wait(lambda:U.GetForegroundWindow()==launcher and not U.IsIconic(h));report['native_options_and_return_to_mouse']=True
  point(80,205);press(0);game=wait(lambda:U.FindWindowW('cdcSystemWindowClass','Vitrine Same PID Game'))
  wait(lambda:U.GetForegroundWindow()==game and U.IsIconic(h));time.sleep(1)
  # A confirmed game must remain alive beyond the launcher deadline.
  while time.monotonic()-started<17:
   assert U.IsWindow(game) and app.poll() is None
   time.sleep(.1)
  report['confirmed_game_survives_launcher_deadline']=True
  # The game owns normal controller input now; no synthetic mouse click occurs.
  old=records.read_text().count('click:');press(0);assert records.read_text().count('click:')==old
  assert U.PostMessageW(h,0x800a,0,0);wait(lambda:U.GetForegroundWindow()==h);wait(lambda:bool(state().get('running_game')))
  report['same_pid_game_detected_and_mouse_released']=True
  assert U.PostMessageW(h,0x800a,0,0);wait(lambda:U.GetForegroundWindow()==game);report['guide_resumes_game']=True
  assert U.PostMessageW(game,0x10,0,0);wait(lambda:U.GetForegroundWindow()==h,seconds=10);wait(lambda:not state().get('running_game'));report['game_exit_returns_dashboard']=True
  assert U.PostMessageW(h,0x10,0,0);app.wait(timeout=8);assert app.returncode==0
finally:
 for window in [game,launcher]:
  if window:U.PostMessageW(window,0x10,0,0)
 if app and app.poll() is None:app.kill();app.wait()
(OUT/'result.json').write_text(json.dumps(report,indent=2));print(json.dumps(dict(output=str(OUT),checks=report)),flush=True)
