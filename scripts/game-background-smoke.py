"""Real x86/x64 DLL smoke test against hidden, owned Win32 fixtures.

Uses two actual monitors, or an explicitly requested monitor API double inside
the fixture process. Never activates a window, injects real input, opens a game,
or attaches to any existing process. Builds come from build.rs.
"""
from pathlib import Path
import argparse, ctypes as C, ctypes.wintypes as W, json, mmap, os, shutil, subprocess, sys, threading, time

ROOT = Path(__file__).resolve().parents[1]
USER = C.WinDLL('user32', use_last_error=True)
KERNEL = C.WinDLL('kernel32', use_last_error=True)
USER.GetForegroundWindow.restype = W.HWND
USER.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
USER.SendMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
USER.SendMessageW.restype = W.LPARAM
KERNEL.GetTickCount64.restype = C.c_ulonglong
KERNEL.OpenProcess.argtypes = [W.DWORD, W.BOOL, W.DWORD]
KERNEL.OpenProcess.restype = W.HANDLE
KERNEL.CloseHandle.argtypes = [W.HANDLE]
KERNEL.GetProcessTimes.argtypes = [W.HANDLE] + [C.POINTER(W.FILETIME)] * 4

class Shared(C.Structure):
    _fields_ = [('magic', C.c_uint32), ('version', C.c_uint32), ('game_pid', C.c_uint32), ('owner_pid', C.c_uint32),
                ('game_created', C.c_uint64), ('owner_created', C.c_uint64), ('window', C.c_uint64),
                ('heartbeat', C.c_int64), ('enabled', C.c_int32), ('status', C.c_int32),
                ('error', C.c_int32), ('reserved', C.c_int32)]
assert C.sizeof(Shared) == 64

def creation(pid):
    handle = KERNEL.OpenProcess(0x1000, False, pid)
    assert handle
    try:
        c, e, k, u = W.FILETIME(), W.FILETIME(), W.FILETIME(), W.FILETIME()
        assert KERNEL.GetProcessTimes(handle, C.byref(c), C.byref(e), C.byref(k), C.byref(u))
        return (c.dwHighDateTime << 32) | c.dwLowDateTime
    finally:
        KERNEL.CloseHandle(handle)

def wait(condition, timeout=7):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = condition()
        if value:
            return value
        time.sleep(.05)
    raise AssertionError('Timed out waiting for ' + getattr(condition, '__name__', 'condition'))

class Case:
    def __init__(self, directory, fixture, name='Cuphead.exe', simulate=False):
        self.directory = directory
        directory.mkdir(parents=True)
        self.exe = directory/name
        shutil.copyfile(fixture, self.exe)
        shutil.copyfile(fixture.parent/'xinput1_3.dll', directory/'xinput1_3.dll')
        self.info = directory/'state.json'
        self.app = subprocess.Popen([str(self.exe), str(self.info), *(['--simulate-second-monitor'] if simulate else [])], creationflags=0x08000000)
        self.buffer = None
        self.shared = None
        self.thread = None
        self.stop = threading.Event()
        self.fresh = threading.Event()
        self.fresh.set()
        try:
            initial = wait(self.read)
        except BaseException:
            self.close()
            raise
        self.window = initial['window']
        self.born = initial['born']
        name = f'Local\\Vitrine.Background.{self.app.pid}.{self.born}'
        self.buffer = mmap.mmap(-1, 64, tagname=name)
        self.shared = Shared.from_buffer(self.buffer)
        self.shared.magic = 0x56424731
        self.shared.version = 1
        self.shared.game_pid = self.app.pid
        self.shared.game_created = self.born
        self.shared.owner_created = creation(os.getpid())
        self.shared.owner_pid = os.getpid()
        self.shared.window = self.window
        self.shared.heartbeat = KERNEL.GetTickCount64()
        def heartbeat():
            while not self.stop.wait(.1):
                if self.fresh.is_set():
                    self.shared.heartbeat = KERNEL.GetTickCount64()
        self.thread = threading.Thread(target=heartbeat)
        self.thread.start()

    def read(self):
        if self.app.poll() is not None:
            raise AssertionError(f'Fixture exited with {self.app.returncode}; two monitors are required (77 means one monitor).')
        try:
            return json.loads(self.info.read_text())
        except (OSError, json.JSONDecodeError):
            return None

    def attach(self, helper, born=None, exe=None, root=None):
        result = subprocess.run([str(helper), str(self.app.pid), str(self.born if born is None else born),
                                 str(self.exe if exe is None else exe), str(self.window),
                                 str(self.directory if root is None else root)],
                                capture_output=True, timeout=12, creationflags=0x08000000)
        return result.returncode

    def spoofed(self):
        data = self.read()
        return data and all(data[k] == self.window for k in ['foreground', 'focus', 'active'])

    def normal(self):
        data = self.read()
        return data and data['foreground'] != self.window and data['focus'] != self.window

    def close(self):
        if self.shared is not None:
            self.shared.enabled = 0
        if self.app.poll() is None:
            if getattr(self, 'window', None):
                USER.PostMessageW(self.window, 0x10, 0, 0)
            try:
                self.app.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.app.terminate()
                self.app.wait(timeout=3)
        self.stop.set()
        if self.thread is not None:
            self.thread.join()
        self.shared = None
        if self.buffer is not None:
            self.buffer.close()

def run_arch(arch, target, profile, out, windows, simulate):
    helpers = target/profile/'media/background'
    helper = helpers/arch/'vitrine_background_host.exe'
    fixtures = list((target/profile/'build').glob(f'vitrine-*/out/background/{arch}/Cuphead.exe'))
    if not fixtures:
        raise SystemExit('Build the native fixtures first: cargo test --release --bins')
    fixture = max(fixtures, key=lambda p: p.stat().st_mtime)
    report = {}
    case = Case(out/arch/'compatible', fixture, simulate=simulate)
    windows.add(case.window)
    try:
        assert case.normal()
        report['monitor_scenario'] = 'simulated' if case.read()['simulated_monitor'] else 'physical'
        assert case.attach(helper, born=case.born + 1) == 3
        report['recycled_pid_identity_refused'] = True
        assert case.attach(helper, exe=case.directory/'different.exe') == 3
        report['changed_executable_refused'] = True
        other = 'x86' if arch == 'x64' else 'x64'
        assert case.attach(helpers/other/'vitrine_background_host.exe') == 4
        report['wrong_architecture_refused'] = True
        assert case.attach(helper, root=out/arch/'outside') == 5
        report['outside_installation_refused'] = True
        marker = case.directory/'start_protected_game.exe'
        marker.write_bytes(b'fixture marker; never executed')
        assert case.attach(helper) == 5
        marker.unlink()
        folder = case.directory/'BattlEye'
        folder.mkdir()
        assert case.attach(helper) == 5
        folder.rmdir()
        report['protected_launcher_and_directory_refused'] = True
        original_owner = case.shared.owner_created
        case.shared.owner_created += 1
        assert case.attach(helper) == 6
        case.shared.owner_created = original_owner
        report['owner_identity_refused'] = True

        assert case.attach(helper) == 0
        assert case.shared.status == 1
        assert case.normal()
        report['dll_acknowledged_and_disabled_is_passthrough'] = True
        USER.PostMessageW(case.window, 0x8000 + 104, 0, 0)
        wait(lambda: case.read()['clip_left'] == 11)
        case.shared.enabled = 1
        wait(case.spoofed)
        wait(lambda: case.read()['clip_clears'] == 1)
        USER.PostMessageW(case.window, 0x8000 + 104, 0, 0)
        time.sleep(.1)
        assert case.read()['clip_left'] == -10000
        report['game_cursor_capture_released_and_not_reapplied'] = True
        report['foreground_focus_and_active_spoofed_locally'] = True
        before = case.read()
        foreground = USER.GetForegroundWindow() or 0
        USER.SendMessageW(case.window, 0x8, foreground, 0)  # WM_KILLFOCUS
        USER.SendMessageW(case.window, 0x6, 0, foreground)  # WM_ACTIVATE / WA_INACTIVE
        USER.SendMessageW(case.window, 0x100, 0x41, 0)     # synthetic WM_KEYDOWN only to our fixture
        time.sleep(.15)
        after = case.read()
        assert all(after[k] == before[k] for k in ['lost_focus', 'inactive', 'keys'])
        report['focus_loss_and_desktop_key_messages_blocked'] = True
        USER.PostMessageW(case.window, 0x8000 + 101, 0, 0)
        wait(lambda: case.read()['xinput'] == 1)
        report['late_loaded_xinput_remains_enabled'] = True
        USER.PostMessageW(case.window, 0x8000 + 106, 0, 0)
        wait(lambda: case.read()['dinput'] > 0)
        wait(lambda: case.read()['dinput_patched'])
        reads = case.read()['dinput']
        wait(lambda: case.read()['dinput'] > reads + 3)
        report['late_loaded_directinput_hooked_and_still_reads'] = True

        case.shared.enabled = 0
        wait(case.normal)
        wait(lambda: case.read()['xinput'] == 0)
        before = case.read()
        USER.SendMessageW(case.window, 0x8, foreground, 0)
        USER.SendMessageW(case.window, 0x100, 0x41, 0)
        wait(lambda: case.read()['lost_focus'] > before['lost_focus'] and case.read()['keys'] > before['keys'])
        report['disable_restores_messages_and_xinput_request'] = True

        USER.PostMessageW(case.window, 0x8000 + 104, 0, 0)
        wait(lambda: case.read()['clip_left'] == 11)
        USER.PostMessageW(case.window, 0x8000 + 105, 0, 0)
        wait(lambda: case.read()['clip_left'] == 500)
        case.shared.enabled = 1
        wait(case.spoofed)
        time.sleep(.15)
        assert case.read()['clip_clears'] == 1 and case.read()['clip_left'] == 500
        report['cursor_capture_owned_by_another_app_preserved'] = True

        case.shared.enabled = 1
        wait(case.spoofed)
        case.fresh.clear()
        time.sleep(.12)
        case.shared.heartbeat = max(1, KERNEL.GetTickCount64() - 3000)
        wait(case.normal)
        report['expired_lease_restores_normal_input'] = True
        case.fresh.set()
        wait(case.spoofed)
        report['renewed_lease_resumes_mode'] = True

        owner = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(30)'], creationflags=0x08000000)
        try:
            case.shared.owner_created = creation(owner.pid)
            case.shared.owner_pid = owner.pid
            time.sleep(.25)
            wait(case.spoofed)
            owner.terminate()
            owner.wait(timeout=3)
            wait(case.normal)
            report['owner_exit_restores_normal_input'] = True
        finally:
            if owner.poll() is None:
                owner.terminate()
                owner.wait(timeout=3)
        case.shared.owner_created = original_owner
        case.shared.owner_pid = os.getpid()
        wait(case.spoofed)
        case.shared.status = 0
        assert case.attach(helper) == 0
        report['existing_dll_reconnects_without_unload'] = True
        shutil.copyfile(case.directory/'xinput1_3.dll', case.directory/'EasyAntiCheat.dll')
        USER.PostMessageW(case.window, 0x8000 + 103, 0, 0)
        wait(lambda: case.shared.status == -2)
        wait(case.normal)
        report['late_protected_module_disables_mode'] = True
    finally:
        case.close()

    unknown = Case(out/arch/'unlisted', fixture, 'Unknown.exe', simulate=simulate)
    windows.add(unknown.window)
    try:
        # No executable list any more: any game without protection markers is accepted.
        assert unknown.attach(helper) == 0
        assert unknown.shared.status == 1
        assert unknown.normal()
        report['unlisted_executable_accepted'] = True
    finally:
        unknown.close()
    return report

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--target-dir', type=Path, default=ROOT/'target')
    parser.add_argument('--profile', choices=['release', 'debug'], default='release')
    parser.add_argument('--simulate-second-monitor', action='store_true', help='Allow a process-local monitor API double when the second display is disconnected')
    args = parser.parse_args()
    # The repository path exceeds Win32's 260-character CreateProcess limit.
    out = args.target_dir.resolve()/'game-background-smoke'/str(time.time_ns())
    out.mkdir(parents=True)
    report = {}
    windows = set()
    foreground_before = USER.GetForegroundWindow() or 0
    samples = []
    stop = threading.Event()
    def observer():
        while not stop.wait(.02):
            samples.append(USER.GetForegroundWindow() or 0)
    thread = threading.Thread(target=observer)
    thread.start()
    try:
        for arch in ['x64', 'x86']:
            report[arch] = run_arch(arch, args.target_dir.resolve(), args.profile, out, windows, args.simulate_second_monitor)
        assert not any(window in windows for window in samples)
        report['no_fixture_ever_took_foreground'] = True
        report['original_foreground_preserved'] = foreground_before == (USER.GetForegroundWindow() or 0)
    finally:
        stop.set()
        thread.join()
        (out/'result.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({'artifact': str(out/'result.json'), 'checks': report}, indent=2))

if __name__ == '__main__':
    main()
