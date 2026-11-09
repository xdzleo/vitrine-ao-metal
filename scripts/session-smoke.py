"""Exercise the actual Win32 game/dashboard session using disposable game windows.

No Steam or Xbox writes. Only the two executables compiled below are launched,
and all cleanup is restricted to child processes started by this test.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, json, subprocess, time, os
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/session-smoke';OUT.mkdir(parents=True,exist_ok=True)
USER=C.WinDLL('user32',use_last_error=True)
USER.GetForegroundWindow.restype=W.HWND
USER.IsIconic.argtypes=[W.HWND]
USER.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
USER.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
CALLBACK=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
USER.EnumWindows.argtypes=[CALLBACK,W.LPARAM]
USER.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]
USER.GetClassNameW.argtypes=[W.HWND,W.LPWSTR,C.c_int]

def windows():
    found=[]
    @CALLBACK
    def visit(hwnd,_):
        title=C.create_unicode_buffer(256);klass=C.create_unicode_buffer(256);pid=W.DWORD()
        USER.GetWindowTextW(hwnd,title,256);USER.GetClassNameW(hwnd,klass,256)
        USER.GetWindowThreadProcessId(hwnd,C.byref(pid))
        found.append((hwnd,pid.value,title.value,klass.value));return True
    USER.EnumWindows(visit,0);return found
def wait(predicate,seconds=12):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        value=predicate()
        if value:return value
        time.sleep(.025)
    raise AssertionError('Timed out waiting for session transition; foreground='+str([v for v in windows() if v[1]==front_pid()]))
def front_pid():
    pid=W.DWORD();USER.GetWindowThreadProcessId(USER.GetForegroundWindow(),C.byref(pid));return pid.value

source=OUT/'Fixture.cs'
source.write_text('''using System; using System.Drawing; using System.Windows.Forms;
class Fixture { [STAThread] static void Main() {
var f=new Form(); f.Text="Vitrine Fixture "+System.IO.Path.GetFileNameWithoutExtension(Application.ExecutablePath);
f.BackColor=Color.FromArgb(20,31,54);f.FormBorderStyle=FormBorderStyle.None;f.WindowState=FormWindowState.Maximized;
f.Controls.Add(new Label {Text=f.Text+" — janela de teste, nenhum jogo real",ForeColor=Color.White,
Font=new Font("Segoe UI",24),AutoSize=true,Left=100,Top=100});
var timer=new Timer();timer.Interval=120000;timer.Tick+=(a,b)=>f.Close();timer.Start();Application.Run(f);
} }''',encoding='utf-8')
first=OUT/'GameA.exe';second=OUT/'GameB.exe'
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe',
               '/r:System.Windows.Forms.dll','/r:System.Drawing.dll','/out:'+str(first),str(source)],check=True)
second.write_bytes(first.read_bytes())
log=(OUT/'vitrine.log').open('w',encoding='utf-8')
supervised=os.environ.get('VITRINE_TEST_SUPERVISED')=='1'
app=subprocess.Popen([str(Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/release')))/('vitrine_shell.exe' if supervised else 'vitrine.exe')),*(['--'] if supervised else []),'--session-test-first',str(first),
    '--session-test-second',str(second)],cwd=ROOT,env=dict(os.environ,LOCALAPPDATA=str(OUT/"profile")),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
report={}
try:
    def launched_pid():
        try:events=[json.loads(line) for line in (OUT/'profile/Vitrine/recovery.jsonl').read_text().splitlines()]
        except FileNotFoundError:return None
        start=next((i for i,r in enumerate(events) if r['event']=='supervisor-start' and r['pid']==app.pid),len(events))
        return next((r['pid'] for r in events[start:] if r['event']=='launch'),None)
    main_pid=wait(launched_pid) if supervised else app.pid
    report["supervised_entrypoint"]=supervised
    main=wait(lambda:next((w for w in windows() if w[1]==main_pid and w[3]!='Vitrine.AchievementOverlay' and w[2]=='Tungsten'),None))
    game_a=wait(lambda:next((w for w in windows() if w[2]=='Vitrine Fixture GameA'),None))
    wait(lambda:USER.IsIconic(main[0]));report['launch_minimizes_dashboard']=True
    wait(lambda:front_pid()==game_a[1])
    start=time.perf_counter();USER.PostMessageW(main[0],0x8000+10,0,0)
    wait(lambda:front_pid()==main_pid and not USER.IsIconic(main[0]));report['guide_returns_dashboard_ms']=(time.perf_counter()-start)*1000
    USER.PostMessageW(main[0],0x8000+10,0,0)
    wait(lambda:front_pid()==game_a[1]);report['guide_resumes_same_game']=True
    USER.PostMessageW(main[0],0x8000+10,0,0);wait(lambda:front_pid()==main_pid)
    USER.PostMessageW(main[0],0x8000+11,0,0)
    game_b=wait(lambda:next((w for w in windows() if w[2]=='Vitrine Fixture GameB'),None))
    wait(lambda:not any(w[1]==game_a[1] for w in windows()));report['switch_closes_previous_game']=True
    wait(lambda:USER.IsIconic(main[0]));report['second_game_minimizes_dashboard']=True
    USER.PostMessageW(game_b[0],0x10,0,0)
    wait(lambda:front_pid()==main_pid and not USER.IsIconic(main[0]));report['closing_game_returns_dashboard']=True
    USER.PostMessageW(main[0],0x10,0,0);app.wait(timeout=8)
    assert app.returncode==0
finally:
    for hwnd,_,title,_ in windows():
        if title in ('Vitrine Fixture GameA','Vitrine Fixture GameB'):USER.PostMessageW(hwnd,0x10,0,0)
    if app.poll() is None:app.terminate();app.wait(timeout=5)
    log.close()
    (OUT/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
print(json.dumps(report,indent=2))
