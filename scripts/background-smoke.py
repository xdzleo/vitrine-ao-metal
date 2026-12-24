"""Render and inspect the production dashboard without showing any test window.
No focus, real controller, external launcher or notification overlay. The same
DX12 draw/copy/fence path runs, but Present and display-latency claims are excluded.
"""
from pathlib import Path
import ctypes as C,ctypes.wintypes as W,subprocess,os,time,json
ROOT=Path(__file__).resolve().parents[1];BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))
OUT=ROOT/'artifacts/background-test'/str(time.time_ns());OUT.mkdir(parents=True)
U=C.WinDLL('user32');U.IsWindowVisible.argtypes=[W.HWND];U.GetForegroundWindow.restype=W.HWND
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def owned_windows(pid):
 found=[]
 @CALL
 def visit(h,_):
  owner=W.DWORD();U.GetWindowThreadProcessId(h,C.byref(owner))
  if owner.value==pid:found.append(h)
  return True
 U.EnumWindows(visit,0);return found
report={}
for name,args in [('home-4k',['--home']),('library-4k',['--library']),('settings-4k',['--settings']),('synthetic-5000',['--library','--games','5000'])]:
 directory=OUT/name;directory.mkdir();image=directory/'frame.bmp';observed=False;app=None
 try:
  with (directory/'app.log').open('w',encoding='utf-8') as log:
   app=subprocess.Popen([str(BIN/'vitrine.exe'),'--background-test','--console-test-dir',str(directory),'--ui-size','3840x2160',*args,'--frames','8','--shot',str(image)],cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
   deadline=time.monotonic()+30
   while app.poll() is None:
    assert time.monotonic()<deadline,'Background render did not finish'
    windows=owned_windows(app.pid);observed|=bool(windows)
    assert not any(U.IsWindowVisible(h) for h in windows),'A test window became visible'
    owner=W.DWORD();U.GetWindowThreadProcessId(U.GetForegroundWindow(),C.byref(owner))
    assert owner.value!=app.pid,'Background test stole foreground'
    time.sleep(.01)
   assert app.returncode==0,(name,app.returncode)
  assert observed and image.is_file()
  from PIL import Image,ImageStat
  im=Image.open(image);assert im.size==(3840,2160)
  assert max(ImageStat.Stat(im).stddev[:3])>5,'Blank frame'
  im.save(directory/'frame.png');im.thumbnail((1920,1080));im.save(directory/'preview.png')
  state=json.loads((directory/'state.json').read_text(encoding='utf-8'))
  report[name]={'hidden_throughout':True,'never_foreground':True,'size':[3840,2160],'screen':state['screen'],'frames':state['frame']}
  print(json.dumps({name:report[name]}),flush=True)
 finally:
  if app and app.poll() is None:app.kill();app.wait()
(OUT/'result.json').write_text(json.dumps(report,indent=2));print(json.dumps({'output':str(OUT)}),flush=True)
