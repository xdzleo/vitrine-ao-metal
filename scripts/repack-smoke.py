"""Build the fake Inno repack and run the end-to-end install tests against it.

Nothing is downloaded and no real game is involved: the installer is compiled
here, the zip is served from localhost, and everything lands in artifacts/.
Usage: repack-smoke.py --iscc PATH\\ISCC.exe  (CARGO_TARGET_DIR is honored)
"""
from pathlib import Path
import argparse, os, shutil, subprocess

ROOT = Path(__file__).resolve().parents[1]

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--iscc', type=Path, required=True)
    p.add_argument('--work', type=Path, default=ROOT/'artifacts/repack-smoke')
    a = p.parse_args()
    work = a.work.resolve()
    if work.exists():
        shutil.rmtree(work)
    payload = work/'payload'
    payload.mkdir(parents=True)
    # Never executed. Sizes matter: the game must outweigh what sits beside it.
    (payload/'Jogo.exe').write_bytes(b'MZ' + bytes(4*1024*1024))
    (payload/'Config.exe').write_bytes(b'MZ' + bytes(16*1024))
    (payload/'vcredist_x64.exe').write_bytes(b'MZ' + bytes(16*1024*1024))
    out = work/'setup'
    for extra in [[], ['/DFALHAR']]:
        subprocess.run([str(a.iscc), '/Qp', f'/DOutDir={out}', f'/DPayloadDir={payload}', *extra,
                        str(ROOT/'scripts/repack-fixture.iss')], check=True)
    env = dict(os.environ,
        VITRINE_REPACK_SETUP=str(out/'setup.exe'),
        VITRINE_REPACK_SETUP_FALHA=str(out/'setup-falha.exe'),
        VITRINE_REPACK_ROOT=str(work/'run'))
    subprocess.run(['cargo', 'test', '--release', '--bin', 'vitrine', '--', '--ignored', '--nocapture',
                    '--test-threads', '1', 'download::tests::repack_'], cwd=ROOT, env=env, check=True)
    shutil.rmtree(work, ignore_errors=True)
    print('repack smoke ok')

if __name__ == '__main__':
    main()
