"""Install, upgrade, launch and uninstall the TEST identity in Program Files.

Requires an elevated process. Never invokes the production installer or touches
production registry keys, game executables or the real user's Vitrine profile.
"""
from pathlib import Path
import argparse, ctypes, hashlib, json, os, struct, subprocess, time, winreg

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT/'artifacts/installer-smoke'/str(time.time_ns())
APP = Path(os.environ['ProgramFiles'])/'Vitrine Installer Test'
KEY = r'Software\VitrineInstallerTest'
ARP = r'Software\Microsoft\Windows\CurrentVersion\Uninstall\Vitrine.InstallerTest_is1'
APPPATH = r'Software\Microsoft\Windows\CurrentVersion\App Paths\vitrine-installer-test.exe'
READ = winreg.KEY_READ | winreg.KEY_WOW64_64KEY

def value(key, name):
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key, 0, READ) as handle:
        return winreg.QueryValueEx(handle, name)[0]

def exists(key):
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key, 0, READ): return True
    except FileNotFoundError: return False

def run(argv, **kwargs):
    result = subprocess.run([str(a) for a in argv], timeout=120, **kwargs)
    assert result.returncode == 0, (argv[0], result.returncode)

def hashes():
    manifest = json.loads((APP/'BUILD.json').read_text())
    for name, info in manifest['files'].items():
        assert hashlib.sha256((APP/name).read_bytes()).hexdigest() == info['sha256'], name
    return len(manifest['files'])

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('setup', type=Path)
    args = p.parse_args()
    assert args.setup.name == 'Vitrine-Installer-Test-Setup.exe', 'TEST installer required'
    assert ctypes.windll.shell32.IsUserAnAdmin(), 'Run from an elevated developer shell'
    assert APP.parent.resolve() == Path(os.environ['ProgramFiles']).resolve()
    assert not APP.exists() and not exists(KEY) and not exists(ARP) and not exists(APPPATH), 'Test identity is already in use'
    OUT.mkdir(parents=True, exist_ok=True)
    fixture = OUT/'user-profile/Vitrine/preserve-fixture.txt'
    fixture.parent.mkdir(parents=True, exist_ok=True)
    fixture.write_text('keep-user-data', encoding='utf-8')
    sentinel = OUT/'game-save-fixture.dat'
    sentinel.write_text('keep-game-save', encoding='utf-8')
    report = {}
    options = ['/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/TASKS=desktopicon']
    try:
        run([args.setup.resolve(), *options, f'/LOG={OUT}/install.log'], creationflags=0x08000000)
        report['default_program_files'] = APP.is_dir()
        assert report['default_program_files']
        report['payload_hashes_checked'] = hashes()
        torrent_version=subprocess.check_output([str(APP/'media/aria2c.exe'),'--version'],creationflags=0x08000000,text=True)
        assert 'aria2 version 1.37.0' in torrent_version and 'BitTorrent' in torrent_version
        report['installed_torrent_runtime_hidden_start']=True
        magnets=subprocess.check_output([str(APP/'torrent_host.exe'),'--teste'],creationflags=0x08000000,text=True)
        assert json.loads(magnets)=={'ok':True},magnets
        report['installed_magnet_engine_starts']=True

        assert value(KEY, 'InstallLocation') == str(APP)
        version = json.loads((APP/'BUILD.json').read_text())['version']
        assert value(KEY, 'Version') == version
        assert value(ARP, 'DisplayVersion') == version
        assert value(ARP, 'DisplayIcon').startswith(str(APP/'vitrine.exe'))
        assert value(ARP, 'UninstallString') == '"'+str(APP/'unins000.exe')+'"'
        assert value(APPPATH, '') == str(APP/'vitrine_shell.exe')
        report['machine_registry_and_uninstaller'] = True
        group = Path(os.environ['ProgramData'])/'Microsoft/Windows/Start Menu/Programs/Vitrine Installer Test'
        desktop = Path(os.environ['PUBLIC'])/'Desktop/Vitrine Installer Test.lnk'
        assert (group/'Vitrine Installer Test.lnk').exists() and (group/'Guia da Vitrine.lnk').exists() and desktop.exists()
        shortcut = str(group/'Vitrine Installer Test.lnk').replace("'", "''")
        target = subprocess.check_output(['powershell','-NoProfile','-Command',
            f"(New-Object -ComObject WScript.Shell).CreateShortcut('{shortcut}').TargetPath"], text=True).strip()
        assert target == str(APP/'vitrine_shell.exe')
        report['start_menu_desktop_targets'] = True
        assert (group/'Recuperação da Vitrine.lnk').exists()
        # Reinstall is the same upgrade path (same AppId, directory and uninstaller).
        run([args.setup.resolve(), *options, f'/LOG={OUT}/upgrade.log'], creationflags=0x08000000)
        hashes(); assert value(KEY, 'Version') == version
        assert fixture.read_text() == 'keep-user-data' and sentinel.read_text() == 'keep-game-save'
        report['upgrade_preserves_data'] = True
        exe = (APP/'vitrine.exe').read_bytes(); pe = struct.unpack_from('<I', exe, 60)[0]
        assert struct.unpack_from('<H', exe, pe+24+68)[0] == 2
        report['gui_subsystem_no_console'] = True
        env = dict(os.environ, LOCALAPPDATA=str(OUT/'user-profile'))
        with (OUT/'installed-app.log').open('w', encoding='utf-8') as log:
            # No CREATE_NO_WINDOW override: the production PE itself must be GUI.
            run([APP/'vitrine.exe','--background-test','--console-test-dir',OUT/'hidden-render','--games','40','--ui-size','3840x2160','--shot',OUT/'installed-4k.bmp'],
                cwd=APP,env=env,stdout=log,stderr=subprocess.STDOUT)
        report['installed_dashboard_hidden_render']=True
        capture = (OUT/'installed-4k.bmp').read_bytes()
        width,height = struct.unpack_from('<ii', capture,18)
        assert (width,abs(height)) == (3840,2160)
        report['installed_app_4k_render'] = True
        hashes()
    finally:
        uninstaller = APP/'unins000.exe'
        if uninstaller.exists():
            run([uninstaller,*options[:3],f'/LOG={OUT}/uninstall.log'],creationflags=0x08000000)
            deadline=time.monotonic()+30
            while (APP.exists() or exists(ARP)) and time.monotonic()<deadline: time.sleep(.1)
        report['uninstall_removes_program_and_registry'] = not APP.exists() and not exists(KEY) and not exists(ARP) and not exists(APPPATH)
        report['uninstall_preserves_data'] = fixture.read_text() == 'keep-user-data' and sentinel.read_text() == 'keep-game-save'
        report['uninstall_removes_shortcuts'] = not (Path(os.environ['PUBLIC'])/'Desktop/Vitrine Installer Test.lnk').exists()
        (OUT/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    assert all(report.values()), report
    print(json.dumps({'output':str(OUT),'checks':report},indent=2))

if __name__ == '__main__': main()
