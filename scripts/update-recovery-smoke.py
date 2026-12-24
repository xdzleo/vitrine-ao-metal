"""Real supervisor update failures, isolated profiles and disposable executables."""
from pathlib import Path
import subprocess,os,time,json,hashlib,ctypes as C,ctypes.wintypes as W
ROOT=Path(__file__).resolve().parents[1]
BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/debug')))
OUT=ROOT/'artifacts/update-recovery'/str(time.time_ns());OUT.mkdir(parents=True)
source=OUT/'UpdateFixture.cs'
source.write_text(r'''
using System;using System.IO;using System.Threading;using System.Diagnostics;
class UpdateFixture {
 [STAThread] static void Main(){
  string dir=Path.GetDirectoryName(System.Reflection.Assembly.GetExecutingAssembly().Location);
  string mode=File.ReadAllText(Path.Combine(dir,"mode.txt")).Trim();
  string data=Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA"),"Vitrine");
  File.AppendAllText(Path.Combine(data,"update-fixture.log"),mode+" "+Process.GetCurrentProcess().Id+"\n");
  if(mode=="crash"){Environment.Exit(42);return;}
  if(mode=="hang"){Thread.Sleep(60000);return;}
  string prefix=Environment.GetEnvironmentVariable("VITRINE_SUPERVISOR_EVENTS");
  using(var ready=EventWaitHandle.OpenExisting(prefix+".ready"))ready.Set();
  using(var pulse=EventWaitHandle.OpenExisting(prefix+".pulse")){
   int frames=mode=="healthy"?125:3;
   for(int i=0;i<frames;i++){pulse.Set();Thread.Sleep(100);}
  }
 }
}''',encoding='utf-8')
fixture=OUT/'Fixture.exe'
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe','/out:'+str(fixture),str(source)],check=True)
U=C.WinDLL('user32',use_last_error=True)
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)];U.GetClassNameW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def recovery_window(pid):
 found=[]
 @CALL
 def visit(h,_):
  p=W.DWORD();name=C.create_unicode_buffer(256);U.GetWindowThreadProcessId(h,C.byref(p));U.GetClassNameW(h,name,256)
  if p.value==pid and name.value=='Vitrine.Recovery':found.append(h)
  return True
 U.EnumWindows(visit,0);return next(iter(found),None)
def action(h,code):
 assert U.PostMessageW(h,0x8014,code,0);time.sleep(.08)
K=C.WinDLL('kernel32',use_last_error=True)
K.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD];K.OpenProcess.restype=W.HANDLE
K.TerminateProcess.argtypes=[W.HANDLE,W.UINT];K.WaitForSingleObject.argtypes=[W.HANDLE,W.DWORD];K.CloseHandle.argtypes=[W.HANDLE]
K.QueryFullProcessImageNameW.argtypes=[W.HANDLE,W.DWORD,W.LPWSTR,C.POINTER(W.DWORD)]
def wait(fn,limit=15):
 end=time.monotonic()+limit
 while time.monotonic()<end:
  if value:=fn():return value
  time.sleep(.025)
 raise AssertionError('Update recovery timed out')
def records(profile):
 try:return [json.loads(s) for s in (profile/'Vitrine/recovery.jsonl').read_text().splitlines()]
 except (OSError,json.JSONDecodeError):return []
def exact_child(pid,path):
 h=K.OpenProcess(0x101001,False,pid)
 if not h:return None
 name=C.create_unicode_buffer(32768);n=W.DWORD(32768)
 if not K.QueryFullProcessImageNameW(h,0,name,C.byref(n)) or Path(name.value).resolve()!=path.resolve():
  K.CloseHandle(h);raise AssertionError('Unexpected fixture process')
 return h
def case(mode):
 folder=OUT/mode;folder.mkdir();profile=folder/'profile';root=profile/'Vitrine/updates'
 base=folder/'base';base.mkdir();(base/'vitrine.exe').write_bytes(fixture.read_bytes());(base/'mode.txt').write_text('baseline')
 slot='99.1.0-1234567890abcdef';directory=root/'versions'/slot;directory.mkdir(parents=True)
 data=fixture.read_bytes() if mode!='spawn-error' else b'MZ-invalid-PE'
 names=['vitrine.exe','steam_achievements.exe','ui_bridge.exe','dstorage.dll','dstoragecore.dll']
 manifest={'format':1,'version':'99.1.0','minimum_supervisor':'1.7.0','files':{n:{'bytes':len(data),'sha256':hashlib.sha256(data).hexdigest()} for n in names}}
 for n in names:(directory/n).write_bytes(data)
 (directory/'UPDATE.json').write_text(json.dumps(manifest))
 (directory/'mode.txt').write_text('hang' if mode=='power-loss' else mode)
 state=root/'state.json';state.write_text(json.dumps({'active':slot,'previous':None,'pending':True,'attempted':False,'note':'test'}))
 argv=[str(BIN/'vitrine_shell.exe'),'--test','--test-updates','--test-child',str(base/'vitrine.exe'),'--test-startup-ms','500','--test-hang-ms','500']
 env=dict(os.environ,LOCALAPPDATA=str(profile));log=(folder/'supervisor.log').open('w')
 process=subprocess.Popen(argv,env=env,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
 owned=None
 try:
  if mode=='power-loss':
   entry=wait(lambda:next((e for e in records(profile) if e['event']=='launch'),None))
   owned=exact_child(entry['pid'],directory/'vitrine.exe');assert owned
   process.kill();process.wait(timeout=5)
   assert K.WaitForSingleObject(owned,0)==258,'Dashboard process should be separate from supervisor lifetime'
   K.TerminateProcess(owned,9);assert K.WaitForSingleObject(owned,5000)==0
   process=subprocess.Popen(argv,env=env,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
  process.wait(timeout=20);assert process.returncode==0
  result=json.loads(state.read_text())
  if mode=='healthy':
   assert result['active']==slot and not result['pending'] and not result['attempted']
   assert any(e['event']=='update-healthy' for e in records(profile))
   # Recovery must be able to revert a formerly healthy but now broken renderer.
   shot=folder/'recovery-rollback.bmp'
   process=subprocess.Popen(argv+['--recovery','--ui-size','3840x2160','--test-capture-file',str(shot)],env=env,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
   h=wait(lambda:recovery_window(process.pid))
   for _ in range(4):action(h,3)
   action(h,0)
   for _ in range(4):action(h,3)
   assert U.PostMessageW(h,0x8015,0,0);wait(shot.exists)
   from PIL import Image
   with Image.open(shot) as image:
    assert image.size==(3840,2160);image.resize((1920,1080)).save(folder/'recovery-rollback.png')
   action(h,0);action(h,0) # confirmation defaults to cancel
   assert json.loads(state.read_text())['active']==slot
   for _ in range(4):action(h,3)
   action(h,0);action(h,3);action(h,0)
   process.wait(timeout=10);assert process.returncode==0
   assert json.loads(state.read_text())['active'] is None
   assert 'baseline' in (profile/'Vitrine/update-fixture.log').read_text()
  else:
   assert result['active'] is None and not result['pending']
   assert 'baseline' in (profile/'Vitrine/update-fixture.log').read_text()
   if mode!='power-loss':assert any(e['event'] in ['update-rollback','update-timeout-rollback','update-spawn-rollback'] for e in records(profile))
  return True
 finally:
  if process.poll() is None:process.kill();process.wait(timeout=5)
  if owned:K.CloseHandle(owned)
  # On any failed assertion, stop only a fixture whose exact image matches.
  for event in records(profile):
   if event['event']=='launch':
    for path in [directory/'vitrine.exe',base/'vitrine.exe']:
     try:h=exact_child(event['pid'],path)
     except AssertionError:continue
     if h:K.TerminateProcess(h,0);K.WaitForSingleObject(h,5000);K.CloseHandle(h)
  log.close()
report={}
try:
 for mode in ['crash','hang','spawn-error','healthy','power-loss']:report[mode]=case(mode)
finally:(OUT/'result.json').write_text(json.dumps(report,indent=2))
print(json.dumps({'output':str(OUT),'checks':report},indent=2))
