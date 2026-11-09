"""Exercise the actual Win32 game/dashboard session using disposable game windows.

No Steam or Xbox writes. Only the two executables compiled below are launched,
and all cleanup is restricted to child processes started by this test.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, json, subprocess, time, os
ROOT=Path(__file__).resolve().parents[1]
BIN=Path(os.environ.get('VITRINE_TEST_BIN',str(ROOT/'target/debug')))
OUT=ROOT/'artifacts/capture-smoke'/str(time.time_ns());OUT.mkdir(parents=True,exist_ok=True)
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
var timer=new Timer();timer.Interval=33;int frame=0;timer.Tick+=(a,b)=>{f.BackColor=Color.FromArgb(20+(frame++%80),31,54);f.Invalidate();};timer.Start();var ms=new System.IO.MemoryStream();var bw=new System.IO.BinaryWriter(ms);int samples=48000;
bw.Write(System.Text.Encoding.ASCII.GetBytes("RIFF"));bw.Write(36+samples*2);bw.Write(System.Text.Encoding.ASCII.GetBytes("WAVEfmt "));bw.Write(16);bw.Write((short)1);bw.Write((short)1);bw.Write(48000);bw.Write(96000);bw.Write((short)2);bw.Write((short)16);bw.Write(System.Text.Encoding.ASCII.GetBytes("data"));bw.Write(samples*2);
for(int j=0;j<samples;j++)bw.Write((short)(64*Math.Sin(2*Math.PI*440*j/48000)));ms.Position=0;
var sound=new System.Media.SoundPlayer(ms);sound.PlayLooping();Application.Run(f);sound.Stop();sound.Dispose();ms.Dispose();
} }''',encoding='utf-8')
first=OUT/'GameA.exe';second=OUT/'GameB.exe'
subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe',
               '/r:System.Windows.Forms.dll','/r:System.Drawing.dll','/out:'+str(first),str(source)],check=True)
second.write_bytes(first.read_bytes())

from PIL import Image
log=(OUT/'vitrine.log').open('w',encoding='utf-8')
env=dict(os.environ,LOCALAPPDATA=str(OUT/'profile'),VITRINE_CAPTURE_TEST_DIR=str(OUT/'captures'))
app=subprocess.Popen([str(BIN/'vitrine.exe'),'--session-test-first',str(first),'--session-test-second',str(second),'--console-test','--console-test-dir',str(OUT),'--ui-size','3840x2160'],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
def state():
    try:return json.loads((OUT/'state.json').read_text(encoding='utf-8'))
    except (OSError,json.JSONDecodeError):return {}
def check(**values):return wait(lambda:(s if all(s.get(k)==v for k,v in values.items()) else None) if (s:=state()) else None)
class PROCESS(C.Structure):
    _fields_=[('size',W.DWORD),('usage',W.DWORD),('pid',W.DWORD),('heap',C.c_size_t),('module',W.DWORD),('threads',W.DWORD),('parent',W.DWORD),('priority',W.LONG),('flags',W.DWORD),('exe',W.WCHAR*260)]
K=C.WinDLL('kernel32',use_last_error=True);K.CreateToolhelp32Snapshot.argtypes=[W.DWORD,W.DWORD];K.CreateToolhelp32Snapshot.restype=W.HANDLE
K.Process32FirstW.argtypes=[W.HANDLE,C.POINTER(PROCESS)];K.Process32NextW.argtypes=[W.HANDLE,C.POINTER(PROCESS)];K.CloseHandle.argtypes=[W.HANDLE]
K.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD];K.OpenProcess.restype=W.HANDLE;K.WaitForSingleObject.argtypes=[W.HANDLE,W.DWORD]
def encoder_handle():
    snapshot=K.CreateToolhelp32Snapshot(2,0);row=PROCESS();row.size=C.sizeof(row);more=K.Process32FirstW(snapshot,C.byref(row))
    try:
        while more:
            if row.parent==app.pid and row.exe.lower()=='ffmpeg.exe':return K.OpenProcess(0x100000,False,row.pid)
            more=K.Process32NextW(snapshot,C.byref(row))
    finally:K.CloseHandle(snapshot)
    return None
report={'synthetic_activation_for_background_ui_qa':True}
try:
    main=wait(lambda:next((w for w in windows() if w[1]==app.pid and w[2]=='Tungsten'),None));h=main[0]
    game=wait(lambda:next((w for w in windows() if w[2]=='Vitrine Fixture GameA'),None))
    wait(lambda:USER.IsIconic(h));time.sleep(.25);USER.PostMessageW(h,0x800a,0,0);wait(lambda:not USER.IsIconic(h));USER.PostMessageW(h,0x1c,1,0);check(page='Quick')
    def send(code):
        USER.PostMessageW(h,0x1c,1,0);frame=state().get('frame',0);USER.PostMessageW(h,0x800c,code,0);wait(lambda:state().get('frame',0)>frame or (code==0 and USER.IsIconic(h)))
    def select(n):
        for _ in range(12):send(6)
        for _ in range(n):send(7)
        check(selected=n)
    select(7);send(0)
    image=wait(lambda:next(iter((OUT/'captures').glob('*.png')),None))
    wait(lambda:image.stat().st_size>1000,15)
    USER.PostMessageW(h,0x800a,0,0);wait(lambda:not USER.IsIconic(h));USER.PostMessageW(h,0x1c,1,0);check(page='Quick')
    wait(lambda:'Captura salva' in state().get('capture_message',''),15)
    with Image.open(image) as im:
        im.load();assert min(im.size)>500 and im.getextrema()[0][1]>100
        report['screenshot_pixels']=list(im.size);im.thumbnail((1280,720));im.save(OUT/'screenshot-preview.png')
    select(8);send(0)
    time.sleep(5)
    USER.PostMessageW(h,0x800a,0,0);wait(lambda:not USER.IsIconic(h));USER.PostMessageW(h,0x1c,1,0);check(capture_recording=True);select(8);send(0)
    check(capture_recording=False)
    assert "Vídeo salvo" in state().get("capture_message",""),state()
    movie=next((OUT/'captures').glob('*.mkv'))
    data=json.loads(subprocess.check_output([str(BIN/'media/ffprobe.exe'),'-v','error','-show_streams','-show_format','-of','json',str(movie)],creationflags=0x08000000))
    assert float(data['format']['duration'])>1 and data['streams'][0]['codec_type']=='video',data
    audio=[stream for stream in data['streams'] if stream['codec_type']=='audio'];assert audio,data
    import array,math
    pcm=subprocess.check_output([str(BIN/'media/ffmpeg.exe'),'-v','error','-i',str(movie),'-map','0:a:0','-f','s16le','-ac','1','pipe:1'],creationflags=0x08000000)
    samples=array.array('h',pcm);rms=math.sqrt(sum(x*x for x in samples)/max(1,len(samples)));assert rms>10, rms
    report['game_audio_rms']=rms
    report['video_duration_seconds']=float(data['format']['duration']);report['codec']=data['streams'][0]['codec_name']
    select(9);send(0);check(page='Performance');wait(lambda:state().get('metric_cpu','').endswith('%'))
    USER.PostMessageW(h,0x801f,1,0);path=OUT/'capture-1.bmp'
    wait(lambda:path.exists() and path.stat().st_size>=54+3840*2160*4)
    with Image.open(path) as im:im.resize((1920,1080)).save(OUT/'performance.png')
    report['performance_cpu']=state()['metric_cpu']
    send(1);select(8);send(0)
    # Closing the game must finalize capture and restore Home without another click.
    time.sleep(2);USER.PostMessageW(game[0],0x10,0,0)
    check(screen='Console',page='Home',capture_recording=False)
    wait(lambda:not any(w[1]==game[1] for w in windows()))
    assert 'Vídeo salvo' in state().get('capture_message',''),state()
    report['closing_game_finalizes_recording']=True
    # Use the established relaunch fixture route for a separate crash test.
    USER.PostMessageW(h,0x800b,0,0)
    game=wait(lambda:next((w for w in windows() if w[2]=='Vitrine Fixture GameB'),None))
    USER.PostMessageW(h,0x800a,0,0);wait(lambda:not USER.IsIconic(h));USER.PostMessageW(h,0x1c,1,0)
    select(8);send(0)
    # An abrupt dashboard crash must kill only its encoder, never the game.
    time.sleep(2);encoder=wait(encoder_handle);app.terminate();app.wait(timeout=5)
    assert K.WaitForSingleObject(encoder,5000)==0;K.CloseHandle(encoder);report["encoder_job_reaped_on_crash"]=True
    assert any(w[1]==game[1] for w in windows());report['dashboard_crash_preserves_game']=True
finally:
    if app.poll() is None:app.terminate();app.wait(timeout=5)
    for hwnd,_,title,_ in windows():
        if title in ('Vitrine Fixture GameA','Vitrine Fixture GameB'):USER.PostMessageW(hwnd,0x10,0,0)
    log.close();(OUT/'result.json').write_text(json.dumps(report,indent=2))
print(json.dumps({'output':str(OUT),'checks':report},indent=2))
