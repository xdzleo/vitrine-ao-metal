"""Exercise real controller handlers, offscreen, with an isolated emulator fixture.
Never launches a game or touches the host's account/configuration.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, subprocess, os, time, json, shutil
from PIL import Image

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/classics-controller'/str(time.time_ns());OUT.mkdir(parents=True)
home=OUT/'home';downloads=home/'Downloads';downloads.mkdir(parents=True)
fixture=sorted((ROOT/'artifacts/emulator-smoke').glob('*/fixture.exe'))[-1]
shutil.copyfile(fixture,downloads/'duckstation.exe')
roms=downloads/'Games';roms.mkdir();(roms/'Test & game.chd').write_bytes(b'synthetic-fixture')
U=C.WinDLL('user32');U.GetForegroundWindow.restype=W.HWND
U.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
U.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];U.IsWindowVisible.argtypes=[W.HWND]
CALL=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM);U.EnumWindows.argtypes=[CALL,W.LPARAM]
def owned(pid):
    rows=[]
    @CALL
    def visit(h,_):
        owner=W.DWORD();U.GetWindowThreadProcessId(h,C.byref(owner))
        if owner.value==pid:rows.append(h)
        return True
    U.EnumWindows(visit,0);return rows
config_root=OUT/'profile/Vitrine';config_root.mkdir(parents=True)
(config_root/'emulators.json').write_text(json.dumps({'setups':[{'system':'ps1','executable':str(downloads/'duckstation.exe'),'roots':[]}]}))
app=None
try:
    with (OUT/'app.log').open('w',encoding='utf-8') as log:
        app=subprocess.Popen([str(ROOT/'target/release/vitrine.exe'),'--background-test','--console-test-dir',str(OUT),'--ui-size','3840x2160','--system-panel','6'],cwd=ROOT,
            env=dict(os.environ),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
        def state():
            assert app.poll() is None,'Test app exited'
            assert not any(U.IsWindowVisible(h) for h in owned(app.pid)),'Visible test window'
            owner=W.DWORD();U.GetWindowThreadProcessId(U.GetForegroundWindow(),C.byref(owner));assert owner.value!=app.pid,'Test stole focus'
            try:return json.loads((OUT/'state.json').read_text(encoding='utf-8'))
            except (OSError,ValueError):return {}
        def wait(predicate):
            end=time.monotonic()+30
            while time.monotonic()<end:
                s=state()
                if predicate(s):return s
                time.sleep(.005)
            raise AssertionError(f'Transition timed out: {state()}')
        wait(lambda s:s.get('system_rows')==7 and not s.get('system_busy',True));hwnd=owned(app.pid)[0]
        def send(code,predicate=lambda s:True):
            previous=state()['frame'];U.PostMessageW(hwnd,0x800c,code,0)
            return wait(lambda s:s.get('frame',0)>previous and not s.get('system_busy',True) and predicate(s))
        def choose(label):
            s=state();index=s['system_row_labels'].index(label)
            while s['system_selected']!=index:s=send(7 if s['system_selected']<index else 6)
            return send(0)
        def capture(number):
            path=OUT/f'capture-{number}.bmp';U.PostMessageW(hwnd,0x801f,number,0)
            wait(lambda s:path.exists() and path.stat().st_size>=54+3840*2160*4)
            with Image.open(path) as im:im.save(OUT/f'capture-{number}.png');im.thumbnail((1920,1080));im.save(OUT/f'preview-{number}.png')
        capture(1)
        choose('PlayStation');choose('Selecionar DuckStation');choose('Pasta do emulador');choose('duckstation.exe')
        wait(lambda s:s.get('system_rows')==3);capture(2)
        choose('Adicionar pasta de jogos');choose('Pasta do emulador');choose('Games');choose('Usar esta pasta')
        wait(lambda s:s.get('system_rows')==4);capture(3)
        choose('Atualizar biblioteca');wait(lambda s:s.get('system_rows')==7)
        cache=OUT/'profile/Vitrine/classics.json';games=json.loads(cache.read_text());assert len(games)==1 and games[0]['name']=='Test & game'
        config=json.loads((OUT/'profile/Vitrine/emulators.json').read_text());assert len(config['setups'][0]['roots'])==1
        choose('PlayStation');choose('Remover pasta da busca');wait(lambda s:s.get('system_rows')==3)
        assert (roms/'Test & game.chd').is_file(),'Removing root deleted a game'
        send(1,lambda s:s.get('system_rows')==7);send(1,lambda s:s.get('screen')=='Settings');capture(4)
        def section(index):
            s=state()
            if s.get('settings_focus')=='Actions':s=send(8)
            while s['settings_section']!=index:s=send(7 if s['settings_section']<index else 6)
        section(1);send(9);send(7);send(0,lambda s:s.get('keyboard'));capture(5);send(1,lambda s:not s.get('keyboard'))
        section(0)
        send(9)
        while state()['settings_action']!=0:send(6)
        send(0,lambda s:s.get('keyboard'));capture(6);send(1,lambda s:not s.get('keyboard'))
        section(7)
        send(9)
        while state()['settings_action']!=2:send(7)
        send(0,lambda s:s.get('page')=='Confirm(Exit)');capture(7);send(1)
        for _ in range(20):send(1,lambda s:True)
        report={'hidden_throughout':True,'never_foreground':True,'api_key_keyboard_and_cancel':True,'source_url_keyboard_and_cancel':True,'explicit_exit_requires_confirmation':True,'controller_executable_picker':True,'controller_rom_folder_picker':True,'installed_classic_imported':True,'remove_root_preserves_games':True,'back_survived':True,'resolution':[3840,2160]}
        (OUT/'result.json').write_text(json.dumps(report,indent=2));print(json.dumps({'output':str(OUT),**report}),flush=True)
finally:
    if app and app.poll() is None:app.kill();app.wait()
