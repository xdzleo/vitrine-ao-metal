"""Package the Windows portable release from an already-built, clean commit.

Python 3.11+, standard library only. Explicit payload: never packages caches,
credentials, source PNGs, build logs or local user data from target/release.
"""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pgo", action="store_true", help="Record the PGO build just produced")
    args = parser.parse_args()
    if command("git", "status", "--porcelain"):
        raise SystemExit("Commit the source changes before packaging the release.")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    built = ROOT / "target/release"
    out = ROOT / "artifacts/releases" / version
    out.mkdir(parents=True, exist_ok=True)
    payload = {}
    for name in ["vitrine.exe", "vitrine_cli.exe", "steam_achievements.exe", "dstorage.dll", "dstoragecore.dll"]:
        data = (built / name).read_bytes()
        assert data[:2] == b"MZ" and len(data) > 4096, name
        payload[name] = data
    for name in ["ambient", "symbols", "brand", "controllers"]:
        relative = f"assets/console/{name}/61a273e74ec6fc88.bc7"
        payload[relative] = (built / relative).read_bytes()
        assert payload[relative] == (ROOT / relative).read_bytes(), f"Stale asset: {name}"
    for name in ["CONTROLLER-NOTICES.md", "controller-provenance.json"]:
        relative = f"assets/console/{name}"
        payload[relative] = (built / relative).read_bytes()
        assert payload[relative] == (ROOT / relative).read_bytes(), f"Stale notice: {name}"
    payload["assets/console/PHOSPHOR-LICENSE.txt"] = (ROOT / "assets/console/icones/PHOSPHOR-LICENSE.txt").read_bytes()
    payload["licenses/ps5ish/LICENSE"] = (ROOT / "assets/temas/ps5ish/LICENSE").read_bytes()
    payload["licenses/ps5ish/ORIGEM.md"] = (ROOT / "assets/temas/ps5ish/imagens/ORIGEM.md").read_bytes()
    payload["licenses/fonts/Lato-OFL.txt"] = (ROOT / "assets/console/fontes/LATO-OFL.txt").read_bytes()
    payload["RELEASE-NOTES.md"] = (ROOT / f"docs/RELEASE-{version}.md").read_bytes()
    payload["README.txt"] = (
        f"Vitrine {version} - Windows x64\n\n"
        "Extraia o ZIP inteiro e execute vitrine.exe.\n"
        "Mantenha steam_achievements.exe, dstorage.dll, dstoragecore.dll e a pasta assets juntos.\n"
        "Configuracoes e caches ficam no perfil do usuario, fora desta pasta.\n\n"
        "Ajustes > Controle: Automatico, Xbox ou PlayStation.\n"
        "A janela usa a resolucao ativa do monitor, incluindo 4K.\n"
        "Requisitos do build: Windows 10/11 x64, CPU x86-64-v3 (AVX2), GPU DirectX 12.\n"
        "Veja RELEASE-NOTES.md para mudancas e limites de validacao.\n"
    ).encode("utf-8")
    manifest = {"version": version, "commit": command("git", "rev-parse", "HEAD"),
                "rustc": command("rustc", "--version"), "target_cpu": "x86-64-v3",
                "lto": "fat", "pgo": args.pgo,
                "files": {n: {"bytes": len(d), "sha256": hashlib.sha256(d).hexdigest()}
                          for n, d in sorted(payload.items())}}
    payload["BUILD.json"] = (json.dumps(manifest, indent=2) + "\n").encode()
    package = out / f"vitrine-{version}-windows-x64.zip"
    with zipfile.ZipFile(package, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name, data in sorted(payload.items()):
            info = zipfile.ZipInfo(name, (2020, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            archive.writestr(info, data, compresslevel=9)
    with zipfile.ZipFile(package) as archive:
        assert archive.testzip() is None
        assert set(archive.namelist()) == set(payload)
        # Verify all bytes after compression, including the precise source commit.
        assert all(archive.read(name) == data for name, data in payload.items())
    digest = hashlib.sha256(package.read_bytes()).hexdigest()
    (out / "SHA256SUMS.txt").write_text(f"{digest}  {package.name}\n", encoding="ascii")
    print(json.dumps({"package": str(package), "bytes": package.stat().st_size,
                      "sha256": digest, "commit": manifest["commit"], "files": len(payload)}))


if __name__ == "__main__":
    main()
