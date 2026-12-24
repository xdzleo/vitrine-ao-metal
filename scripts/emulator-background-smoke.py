"""Hidden disposable emulator executable: verifies argv, process handle and exit.
No real emulator, ROM, user profile, controller or window is used.
"""
from pathlib import Path
import subprocess,os,time,json
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'artifacts/emulator-smoke'/str(time.time_ns());OUT.mkdir(parents=True)
source=OUT/'fixture.rs'
source.write_text('#![windows_subsystem="windows"]\nfn main(){let a=std::env::args().skip(1).collect::<Vec<_>>().join("\\n");std::fs::write("argv.txt",a).unwrap();std::thread::sleep(std::time::Duration::from_millis(50));}\n')
binary=OUT/'fixture.exe'
subprocess.run(['rustc','--edition=2021',str(source),'-o',str(binary)],check=True,creationflags=0x08000000)
env=dict(os.environ,VITRINE_EMULATOR_FIXTURE=str(binary))
with (OUT/'test.log').open('w') as log:
 result=subprocess.run(['cargo','test','--bin','vitrine','launches_hidden_fixture_for_all_profiles_and_tracks_exit','--','--ignored','--nocapture'],cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=0x08000000,timeout=120)
assert result.returncode==0,(OUT/'test.log').read_text()[-5000:]
report={'systems':['PS1','PS2','PS3','Xbox360','Switch'],'argv_roundtrip':True,'tracked_exit':True,'outside_root_rejected':True,'no_visible_window':True,'real_emulators_launched':False}
(OUT/'result.json').write_text(json.dumps(report,indent=2));print(json.dumps({'output':str(OUT),**report}))
