"""Guide -> offscreen 4K dashboard. Never activates windows or uses a controller.
External timings include IPC/state-file polling; internal timings stop at GPU
submission. Neither is physical USB/Bluetooth/scanout input-to-photon latency.
"""
from pathlib import Path
import ctypes as C,ctypes.wintypes as W,json,os,subprocess,time,statistics
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/guide-bench'/str(time.time_ns());OUT.mkdir(parents=True)
U=C.WinDLL('user32');U.GetForegroundWindow.restype=W.HWND
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
U.IsWindowVisible.argtypes=[W.HWND]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def owned(pid):
 out=[]
 @CALL
 def each(hwnd,_):
  owner=W.DWORD();U.GetWindowThreadProcessId(hwnd,C.byref(owner))
  if owner.value==pid:out.append(hwnd)
  return True
 U.EnumWindows(each,0);return out
def summary(values):
 values=sorted(values);return {'n':len(values),'median_ms':statistics.median(values),'p95_ms':values[min(len(values)-1,int(len(values)*.95))],'max_ms':max(values)}
report={}
for name,binary in [('before-1.8.1',ROOT/'artifacts/releases/1.8.1/payload/vitrine.exe'),('after',ROOT/'target/release/vitrine.exe')]:
 if not binary.is_file():raise RuntimeError(f'Missing binary: {binary}')
 directory=OUT/name;directory.mkdir();app=None
 try:
  with (directory/'app.log').open('w',encoding='utf-8') as log:
   app=subprocess.Popen([str(binary),'--background-test','--console-test-dir',str(directory),'--ui-size','3840x2160','--games','547','--home'],cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
   def check():
    assert app.poll() is None,'App exited'
    windows=owned(app.pid);assert not any(U.IsWindowVisible(w) for w in windows),'Visible test window'
    pid=W.DWORD();U.GetWindowThreadProcessId(U.GetForegroundWindow(),C.byref(pid));assert pid.value!=app.pid,'Test stole focus'
    return windows
   def wait_for(predicate):
    until=time.monotonic()+30
    while time.monotonic()<until:
     check()
     try: state=json.loads((directory/'state.json').read_text(encoding='utf-8'))
     except (OSError,ValueError):state={}
     if predicate(state):return state
     time.sleep(.001)
    raise AssertionError('No matching rendered state')
   state=wait_for(lambda s:s.get('frame',0)>=1);hwnd=check()[0]
   values=[]
   for i in range(35):
    frame=state['frame'];start=time.perf_counter_ns();U.PostMessageW(hwnd,0x800a,0,0)
    state=wait_for(lambda s:s.get('page')=='Quick' and s.get('frame',0)>frame)
    if i>=5:values.append((time.perf_counter_ns()-start)/1e6)
    frame=state['frame'];U.PostMessageW(hwnd,0x100,0x1b,0)
    state=wait_for(lambda s:s.get('page')!='Quick' and s.get('frame',0)>frame)
   # Repeated Back and the system's Minimize command cannot exit the dashboard.
   for i in range(100):
    U.PostMessageW(hwnd,0x100,0x1b,0);check();time.sleep(.002)
   if name=='after':U.PostMessageW(hwnd,0x112,0xf020,0);time.sleep(.05);check()
   report[name]={'guide_to_observed_offscreen_state':summary(values),'hidden':True,'never_foreground':True,'repeated_back_survived':True,'physical_latency_measured':False}
   path=directory/'guide-latency.jsonl'
   if path.exists():
    rows=[json.loads(v) for v in path.read_text().splitlines()][5:]
    report[name]['internal_guide_to_submit']=summary([v['submit_ms'] for v in rows])
    report[name]['internal_guide_to_decision']=summary([v['decision_ms'] for v in rows])
    assert all(v['offscreen'] and v['foreground_ms'] is None for v in rows)
   print(json.dumps({name:report[name]}),flush=True)
 finally:
  if app and app.poll() is None:app.kill();app.wait()
(OUT/'result.json').write_text(json.dumps(report,indent=2));print(json.dumps({'output':str(OUT)}),flush=True)
