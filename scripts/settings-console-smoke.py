"""Render every settings category and exercise controller flows OFFSCREEN.
No real account login, recovery process, game, hardware change or foreground UI.
"""
from pathlib import Path
import argparse, ctypes as C, ctypes.wintypes as W, json, os, subprocess, time
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument('--size', default='3840x2160')
p.add_argument('--legacy', action='store_true')
p.add_argument('--binary', type=Path, default=ROOT/'target/release/vitrine.exe')
a = p.parse_args()
width, height = map(int, a.size.split('x'))
OUT = ROOT/'artifacts/settings-console'/f'{time.time_ns()}-{os.getpid()}'; OUT.mkdir(parents=True)
U = C.WinDLL('user32')
U.GetForegroundWindow.restype = W.HWND
U.GetWindowThreadProcessId.argtypes = [W.HWND, C.POINTER(W.DWORD)]
U.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
U.IsWindowVisible.argtypes = [W.HWND]
CALL = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
U.EnumWindows.argtypes = [CALL, W.LPARAM]
def owned(pid):
    result = []
    @CALL
    def visit(h, _):
        owner = W.DWORD(); U.GetWindowThreadProcessId(h, C.byref(owner))
        if owner.value == pid: result.append(h)
        return True
    U.EnumWindows(visit, 0); return result

app = None
try:
    with (OUT/'app.log').open('w', encoding='utf-8') as log:
        app = subprocess.Popen([str(a.binary), '--background-test', '--console-test-dir', str(OUT),
            '--ui-size', a.size, '--settings'], cwd=ROOT, env=dict(os.environ),
            stdout=log, stderr=subprocess.STDOUT, creationflags=0x08000000)
        last_state = {}
        def state():
            global last_state
            assert app.poll() is None, 'App exited unexpectedly'
            assert not any(U.IsWindowVisible(h) for h in owned(app.pid)), 'Visible test window'
            owner = W.DWORD(); U.GetWindowThreadProcessId(U.GetForegroundWindow(), C.byref(owner))
            assert owner.value != app.pid, 'Foreground stolen'
            try: last_state = json.loads((OUT/'state.json').read_text(encoding='utf-8'))
            except (OSError, ValueError): pass
            return last_state
        def wait(predicate):
            deadline = time.monotonic()+35
            while time.monotonic() < deadline:
                s = state()
                if predicate(s): return s
                time.sleep(.005)
            raise AssertionError(f'Transition timed out: {state()}')
        wait(lambda s:s.get('screen') == 'Settings')
        hwnd = owned(app.pid)[0]
        sequence = 0
        def send(code, **expected):
            global sequence
            sequence += 1
            frame = state()['frame']; U.PostMessageW(hwnd, 0x800c, code, sequence)
            # An async worker/clock can render a new frame before this input.
            # Correlate the consumed command, never infer delivery from FPS.
            return wait(lambda s:(s.get('frame',0)>frame if a.legacy else s.get('input_ack')==sequence)
                and all(s.get(k)==v for k,v in expected.items()))
        def capture(number):
            path = OUT/f'capture-{number}.bmp'; U.PostMessageW(hwnd,0x801f,number,0)
            wait(lambda s:path.exists() and path.stat().st_size >= 54+width*height*4)
            with Image.open(path) as im:
                assert im.size == (width,height)
                im.save(OUT/f'capture-{number}.png')
                im.thumbnail((1920,1080)); im.save(OUT/f'preview-{number}.png')
        checks = []
        def category(index):
            if not a.legacy and state()['settings_focus']=='Actions': send(8, settings_focus='Categories')
            while state()['settings_section'] != index:
                current = state()['settings_section']
                send(7 if current < index else 6, settings_section=current+(1 if current<index else -1))
        action_positions = 0
        for index in range(11):
            category(index); capture(index)
            if not a.legacy:
                send(0,settings_focus='Actions',keyboard=False)
                for _ in range(128):
                    at = state()['settings_action']
                    action_positions += 1
                    assert state()['settings_section']==index
                    send(7)
                    if state()['settings_action'] == at: break
                    assert state()['settings_action'] == at + 1
                else: raise AssertionError('Unbounded settings action list')
                capture(20+index)
                send(1,screen='Settings',settings_focus='Categories')
        checks.append(f'all 11 categories and {action_positions} action positions inspected')
        if not a.legacy:
            def select(section, action):
                category(section);send(9,settings_focus='Actions')
                while state()['settings_action'] != action:
                    current=state()['settings_action']
                    send(7 if current<action else 6, settings_action=current+(1 if current<action else -1))
            for section,action,label in [(0,0,'source URL'),(1,1,'Real-Debrid API key'),(2,0,'download folder')]:
                select(section,action);send(0,keyboard=True);capture(40+section)
                send(1,keyboard=False,screen='Settings',settings_focus='Actions')
                checks.append(label+' keyboard opens and cancels without leaving action')
            select(3,0);old=state()['sound_on'];send(0,sound_on=not old);capture(43)
            send(0,sound_on=old);checks.append('sound toggle applied and restored')
            for action,pref in [(1,'Xbox'),(2,'PlayStation'),(0,'Auto')]:
                select(5,action);send(0,controller_icons=pref);capture(44+action)
            checks.append('Xbox, PlayStation and automatic glyphs applied')
            select(5,3);old=state()['games_background'];send(0,games_background=not old)
            capture(47);send(0,games_background=old)
            checks.append('background-game toggle applied and restored without activating native injection')
            select(6,1);old=state()['bridge_auto'];send(0,bridge_auto=not old);send(0,bridge_auto=old)
            checks.append('launcher assistant toggle applied and restored')
            select(8,1);send(0,screen='SystemPanel');wait(lambda s:not s.get('system_busy',True));capture(50)
            # The fixture worker handles system operations, never host hardware.
            for page in ['Network','Storage','Boot','Updates','Audio']:
                send(5,system_page=page);wait(lambda s:not s.get('system_busy',True))
            capture(51);send(1,screen='Settings')
            select(9,0);send(0,screen='SystemPanel',system_page='Emulators')
            wait(lambda s:not s.get('system_busy',True));capture(52);send(1,screen='Settings')
            checks.append('system pages and Classics open and return')
            select(8,2);send(0,page='Confirm(Exit)');send(1,page='Power')
            for _ in range(100): send(1)
            checks.append('explicit exit confirmation and 100 Back presses preserve process')
        report = {'size':[width,height], 'binary':str(a.binary), 'hidden_throughout':True,
            'never_foreground':True,'checks':checks,
            'not_executed':['account authentication','external launcher activation','recovery process','real hardware changes']}
        (OUT/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
        print(json.dumps({'output':str(OUT),**report}),flush=True)
finally:
    if app and app.poll() is None: app.kill(); app.wait()
