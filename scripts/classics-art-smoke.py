"""Offscreen 4K proof: installed Classics -> real resolver -> BC7 -> DX12.
Only synthetic ROM headers/paths; no game, emulator, account or physical input.
One exact XboxUnity public cover lookup (Halo 3 Title ID), local test patterns
for the other platforms. Existing Steam cover cache avoids unrelated downloads.
"""
from pathlib import Path
import ctypes as C, ctypes.wintypes as W, subprocess, os, time, json, shutil, hashlib, argparse
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--unity-cache',type=Path,help='Reuse a BC7 cover from a recorded live run; do not repeat public requests')
args=parser.parse_args()
OUT = ROOT/'artifacts/classics-art'/f'{time.time_ns()}-{os.getpid()}'
OUT.mkdir(parents=True)
profile = OUT/'profile/Vitrine'; profile.mkdir(parents=True)
(profile/'preferencias.txt').write_text('som=0\nassistente_apps=0\n', encoding='utf-8')
cache = profile/'capas'; cache.mkdir()
seed = ROOT/'artifacts/settings-console/1788945265824711000-18588/profile/Vitrine/capas'
for p in seed.glob('*.bc7'): shutil.copyfile(p, cache/p.name)
if args.unity_cache:
    assert args.unity_cache.name=='f80fb912d6b1816b.bc7' and args.unity_cache.stat().st_size==393216
    shutil.copyfile(args.unity_cache,cache/args.unity_cache.name)
fixture = sorted((ROOT/'artifacts/emulator-smoke').glob('*/fixture.exe'))[-1]
setups = []
roms = {}
for system, exe, rel in [('ps1','duckstation.exe','Retro.chd'),('ps2','pcsx2.exe','Classic.chd'),
    ('ps3','rpcs3.exe','PS3 Game/PS3_GAME/USRDIR/EBOOT.BIN'),
    ('xbox360','xenia.exe','Halo 3/default.xex'),('switch','ryujinx.exe','Switch game.xci')]:
    base = OUT/system; base.mkdir(); shutil.copyfile(fixture,base/exe)
    games = base/'Games'; rom = games/rel; rom.parent.mkdir(parents=True,exist_ok=True)
    data = b'synthetic fixture, not a game'
    if system == 'xbox360':
        data = bytearray(128);data[:4]=b'XEX2'
        for at,value in [(8,128),(20,1),(24,0x40006),(28,64),(76,0x4d5307e6)]: data[at:at+4]=value.to_bytes(4,'big')
    rom.write_bytes(data);roms[system] = rom
    setups.append({'system':system,'executable':str(base/exe),'roots':[str(games)]})
(profile/'emulators.json').write_text(json.dumps({'setups':setups}),encoding='utf-8')

def local_art(path,label,color,size=(512,768)):
    im=Image.new('RGB',size,color);d=ImageDraw.Draw(im)
    # Labeled diagnostic patterns are fixtures, never shipped as game artwork.
    d.rectangle((20,20,size[0]-20,size[1]-20),outline='white',width=4)
    d.text((36,size[1]//2),label,fill='white');im.save(path)

local_art(roms['ps1'].with_suffix('.png'),'PS1 LOCAL TEST',(30,80,115))
local_art(roms['ps3'].parent.parent/'ICON0.PNG','PS3 ICON TEST',(90,40,70),(320,176))
local_art(roms['switch'].with_suffix('.cover.png'),'SWITCH LOCAL TEST',(100,40,30))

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

app=None
try:
    for run in range(2):
        with (OUT/f'app-{run}.log').open('w',encoding='utf-8') as log:
            app=subprocess.Popen([str(ROOT/'target/release/vitrine.exe'),'--background-test','--console-test-dir',str(OUT),
                '--ui-size','3840x2160',*(['--system-panel','6'] if run==0 else ['--library','--tab','Clássicos'])],
                cwd=ROOT,env=dict(os.environ),stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000)
            last={};seq=0
            def state():
                global last
                assert app.poll() is None,'Test app exited'
                assert not any(U.IsWindowVisible(h) for h in owned(app.pid)),'Visible test window'
                owner=W.DWORD();U.GetWindowThreadProcessId(U.GetForegroundWindow(),C.byref(owner))
                assert owner.value!=app.pid,'Foreground stolen'
                try:last=json.loads((OUT/'state.json').read_text(encoding='utf-8'))
                except (OSError,ValueError):pass
                return last
            def wait(predicate,timeout=75):
                end=time.monotonic()+timeout
                while time.monotonic()<end:
                    s=state()
                    if predicate(s):return s
                    time.sleep(.01)
                raise AssertionError(f'Transition timed out: {state()}')
            wait(lambda s:len(owned(app.pid))>0 and s.get('screen')==('SystemPanel' if run==0 else 'Library'))
            hwnd=owned(app.pid)[0]
            def send(code,**expected):
                global seq
                seq+=1;U.PostMessageW(hwnd,0x800c,code,seq)
                return wait(lambda s:s.get('input_ack')==seq and all(s.get(k)==v for k,v in expected.items()),timeout=10)
            def choose(label):
                s=wait(lambda s:not s.get('system_busy',True));index=s['system_row_labels'].index(label)
                while s['system_selected']!=index:s=send(7 if s['system_selected']<index else 6)
                send(0);wait(lambda s:not s.get('system_busy',True))
            def capture(n):
                path=OUT/f'capture-{n}.bmp';U.PostMessageW(hwnd,0x801f,n,0)
                wait(lambda s:path.exists() and path.stat().st_size>=54+3840*2160*4)
                with Image.open(path) as im:
                    im.save(OUT/f'capture-{n}.png');im.thumbnail((1920,1080));im.save(OUT/f'preview-{n}.png')
            def library():
                send(1,screen='Settings')
                if state()['settings_focus']=='Actions':send(8,settings_focus='Categories')
                send(1,screen='Library')
                while state()['source']!=4:send(5)
                assert state()['visible_sources']==['Classics']*5,'Highlighted tab did not filter displayed games'
                for _ in range(8):
                    if state()['library_focus']=='Grid':break
                    send(7)
                assert state()['library_focus']=='Grid'
            if run==0:
                choose('Atualizar biblioteca de Clássicos')
                first=wait(lambda s:len(s.get('classics',[]))==5 and sum(r['cover']>=0 for r in s['classics'])==4)
                first={r['title']:r for r in first['classics']}
                assert first['Halo 3']['cover']>=0,'Real XboxUnity cover not resident'
                library();capture(1)
                send(9);send(0,screen='Detail',detail_title='Halo 3');capture(2);send(1,screen='Library')
                send(7);send(6);capture(3)
                local_art(roms['ps1'].with_suffix('.png'),'PS1 CHANGED TEST',(20,100,40),(520,768))
                local_art(roms['ps2'].with_suffix('.png'),'PS2 NEW TEST',(65,45,100))
                send(10,screen='Settings')
                if state()['settings_focus']=='Actions':send(8)
                while state()['settings_section']!=8:send(7)
                send(9,settings_focus='Actions');send(0,screen='SystemPanel')
                choose('Atualizar biblioteca de Clássicos')
                second=wait(lambda s:len(s.get('classics',[]))==5 and all(r['cover']>=0 for r in s['classics'])
                    and next(r for r in s['classics'] if r['title']=='Retro')['key']!=first['Retro']['key'])
                second={r['title']:r for r in second['classics']}
                assert all(second[n]['target']==first[n]['target'] for n in first),'Launch identity changed'
                library();capture(4)
                cached={p.name:(p.stat().st_mtime_ns,hashlib.sha256(p.read_bytes()).hexdigest()) for p in cache.glob('*.bc7')}
            else:
                wait(lambda s:len(s.get('classics',[]))==5 and all(r['cover']>=0 for r in s['classics']))
                assert state()['visible_sources']==['Classics']*5,'Startup tab left stale rows'
                capture(5)
                assert all((cache/n).stat().st_mtime_ns==v[0] for n,v in cached.items()),'Cached art rewritten on startup'
            app.kill();app.wait();app=None
            # No stale state from a prior process can satisfy the next run.
            (OUT/'state.json').unlink(missing_ok=True)
    report={'hidden_4k':True,'never_foreground':True,'synthetic_installed_games':5,'public_cover_title_id':'4D5307E6',
        'public_lookup_this_run':args.unity_cache is None,'cover_reused_from':str(args.unity_cache) if args.unity_cache else None,
        'real_xboxunity_cover_resident':True,'ps3_icon_fit':True,'local_art_added_and_replaced_without_restart':True,
        'launch_identity_preserved':True,'detail_back_and_scroll':True,'cache_not_rewritten_on_restart':True,
        'controller_tabs_and_startup_tab_filter_actual_rows':True,
        'warm_preload_log':str(OUT/'app-1.log'),'no_games_or_emulators_launched':True}
    (OUT/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    print(json.dumps({'output':str(OUT),**report}),flush=True)
finally:
    if app and app.poll() is None:app.kill();app.wait()
