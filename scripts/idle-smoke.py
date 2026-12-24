"""Check actual UI heartbeat/deadlines with an isolated profile and named events.

No real shell policy, games, tokens or power requests. Counts are app-loop waits,
not kernel wakeups. These checks exercise production binaries by default.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, os, subprocess, time, json, uuid, re
ROOT=Path(__file__).resolve().parents[1]
BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))
OUT=ROOT/'artifacts/idle-smoke'/str(time.time_ns());OUT.mkdir(parents=True)
K=C.WinDLL('kernel32',use_last_error=True)
K.CreateEventW.argtypes=[C.c_void_p,W.BOOL,W.BOOL,W.LPCWSTR];K.CreateEventW.restype=W.HANDLE
K.WaitForSingleObject.argtypes=[W.HANDLE,W.DWORD];K.WaitForSingleObject.restype=W.DWORD
K.ResetEvent.argtypes=[W.HANDLE];K.CloseHandle.argtypes=[W.HANDLE]
report={}
def metrics(text):
    return [line for line in text.splitlines() if any(key in line for key in ['despertares','peso no sistema','quadros apresentados','CPU real','quadros desenhados','quadros                     ','primeiro quadro fora da tela','TOTAL ate o primeiro pixel'])]
def run(name,args,supervised=False,seconds=8,profile="shared"):
    prefix='Local\\Vitrine.Child.QA.'+uuid.uuid4().hex
    handles={suffix:K.CreateEventW(None,True,False,prefix+'.'+suffix) for suffix in ['ready','pulse','pause','restart']} if supervised else {}
    assert all(handles.values())
    env=dict(os.environ,LOCALAPPDATA=str(OUT/(name+'-profile')))
    env.pop('VITRINE_SUPERVISOR_EVENTS',None)
    if supervised:env['VITRINE_SUPERVISOR_EVENTS']=prefix
    pulses=[];ready=False;start=time.monotonic();app=None
    try:
        with (OUT/(name+'.log')).open('w',encoding='utf-8') as log:
            app=subprocess.Popen([str(BIN/'vitrine.exe'),'--background-test','--console-test-dir',str(OUT/profile),*args,'--idle',str(seconds)],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
            while app.poll() is None:
                assert time.monotonic()-start<seconds+20,'UI failed to honor idle exit deadline'
                if supervised:
                    ready|=K.WaitForSingleObject(handles['ready'],0)==0
                    if K.WaitForSingleObject(handles['pulse'],50)==0:
                        pulses.append(time.monotonic());K.ResetEvent(handles['pulse'])
                else:time.sleep(.05)
            assert app.returncode==0,app.returncode
        text=(OUT/(name+'.log')).read_text(encoding='utf-8')
        if supervised:
            assert ready,'Actual renderer never signaled ready'
            assert len(pulses)>=seconds-2,('UI heartbeat stopped while idle',len(pulses))
            assert max((b-a for a,b in zip(pulses,pulses[1:])),default=0)<2.5
        report[name]={'completed':True,'pulses':len(pulses),'max_pulse_gap_ms':round(max((b-a for a,b in zip(pulses,pulses[1:])),default=0)*1000,3),'measurements':metrics(text)}
        print(json.dumps({name:report[name]},ensure_ascii=False),flush=True)
        (OUT/'result.json').write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding='utf-8')
    finally:
        if app and app.poll() is None:app.kill();app.wait()
        for handle in handles.values():K.CloseHandle(handle)
# First open populates public cover/shader caches; report separately from idle.
run('cold-home',['--home'],seconds=8)
run('home-idle',['--home'])
run('supervised-library-idle',['--library'],supervised=True)
# Notification timing is covered by unit tests; no overlay windows in hidden QA.
print(json.dumps({'output':str(OUT)}),flush=True)
