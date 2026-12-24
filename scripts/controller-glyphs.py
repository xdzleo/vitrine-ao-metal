"""Import Valve's ready-made colored Steam Input PNGs without redrawing/tinting.

Build-time only: Python + Pillow + Microsoft's texconv. Original PNG bytes are
retained with SHA-256 provenance. The UI loads a premultiplied RGBA BC7 atlas.
Steam is not required at runtime. Use --steam for another source installation.
"""
from pathlib import Path
import argparse
import hashlib
import json
import struct
import subprocess
import urllib.request
from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "artifacts/controller-glyphs"
OUT = ROOT / "assets/console"
DOC = "https://partner.steamgames.com/doc/features/steam_controller/getting_started_for_devs"
TEXCONV_URL = "https://github.com/microsoft/DirectXTex/releases/download/may2026/texconv.exe"
TEXCONV_SHA256 = "dcfdec10244e02cf5037fba089c55fb7e1326b1c8181742d77d15fa5cb5eef06"
BUTTONS = ["accept", "back", "alternate", "search", "left-shoulder", "right-shoulder",
           "left-trigger", "right-trigger", "menu", "view", "dpad"]
FILES = {
    "xbox": ["shared_color_button_a", "shared_color_button_b", "shared_color_button_x",
             "shared_color_button_y", "xbox_lb", "xbox_rb", "xbox_lt", "xbox_rt",
             "xbox_button_start", "xbox_button_select", "shared_dpad"],
    "playstation": ["ps_color_outlined_button_x", "ps_color_outlined_button_circle",
                    "ps_color_outlined_button_square", "ps_color_outlined_button_triangle",
                    "ps5_l1", "ps5_r1", "ps5_l2", "ps5_r2", "ps5_button_options",
                    "ps5_button_create", "ps_dpad"],
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--steam", type=Path, default=Path(r"C:\Program Files (x86)\Steam"))
    args = parser.parse_args()
    WORK.mkdir(parents=True, exist_ok=True)
    originals = OUT / "controller-originals"
    originals.mkdir(parents=True, exist_ok=True)
    atlas = Image.new("RGBA", (1024, 512))
    entries = []
    for family_index, (family, names) in enumerate(FILES.items()):
        for index, name in enumerate(names):
            filename = name + "_md.png"
            # Select an existing contrast variant; never recolor the artwork.
            style = "light" if (family == "xbox" and index >= 4) or index == 10 else "dark"
            relative = Path("controller_base/images/api") / style / filename
            data = (args.steam / relative).read_bytes()
            target = originals / filename
            target.write_bytes(data)
            original = Image.open(target).convert("RGBA")
            assert original.size == (128, 128), (filename, original.size)
            slot = family_index * 16 + index
            x, y = (slot % 8) * 128, (slot // 8) * 128
            # Exact pixels: no scaling, crop, palette changes or synthetic art.
            atlas.paste(original, (x, y))
            assert atlas.crop((x, y, x + 128, y + 128)).tobytes() == original.tobytes()
            entries.append({"family": family, "button": BUTTONS[index], "slot": slot,
                            "file": filename, "sha256": digest(data),
                            "source": relative.as_posix()})
    atlas.save(OUT / "controllers.png")
    preview = Image.new("RGBA", atlas.size, (16, 19, 28, 255))
    preview.alpha_composite(atlas)
    preview.convert("RGB").save(WORK / "controller-sheet.png")

    texconv = WORK / "texconv.exe"
    if not texconv.exists():
        urllib.request.urlretrieve(TEXCONV_URL, texconv)
    assert digest(texconv.read_bytes()) == TEXCONV_SHA256, "texconv checksum mismatch"
    # The in-app cover encoder forces opaque alpha. The official offline
    # compressor preserves icon transparency and supports all BC7 modes.
    subprocess.run([str(texconv), "-nologo", "-y", "-m", "1", "-f", "BC7_UNORM",
                    "-pmalpha", "-bc", "x", "-nogpu", "-o", str(WORK),
                    str(OUT / "controllers.png")], check=True)
    dds = (WORK / "controllers.dds").read_bytes()
    assert dds[:4] == b"DDS " and dds[84:88] == b"DX10"
    assert struct.unpack_from("<I", dds, 128)[0] == 98  # BC7_UNORM
    assert struct.unpack_from("<II", dds, 12) == (512, 1024)
    blocks = dds[148:]
    assert len(blocks) == 1024 * 512
    key = 0xcbf29ce484222325
    for byte in b"console-v1":
        key = ((key ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    (OUT / "controllers").mkdir(exist_ok=True)
    (OUT / "controllers" / f"{key:016x}.bc7").write_bytes(blocks)

    decoded = Image.open(WORK / "controllers.dds").convert("RGBA")
    expected = Image.frombytes("RGBA", atlas.size, atlas.convert("RGBa").tobytes())
    delta = ImageChops.difference(expected, decoded)
    error = sum(sum(i * n for i, n in enumerate(delta.getchannel(c).histogram()))
                for c in "RGBA") / (1024 * 512 * 4)
    assert error < 2.0, f"BC7 mean channel error too high: {error}"
    assert decoded.getpixel((1023, 511)) == (0, 0, 0, 0)
    report = {"provider": "Valve - Steam Input client glyph set", "documentation": DOC,
              "source_style": "original light/dark contrast variants; colored Xbox faces; colored outlined PlayStation faces",
              "originals": "controller-originals/ (unchanged PNG files)", "glyphs": entries,
              "atlas": {"width": 1024, "height": 512, "format": "BC7_UNORM",
                        "alpha": "premultiplied", "bytes": len(blocks),
                        "sha256": digest(blocks), "mean_channel_error_255": error},
              "tool": {"url": TEXCONV_URL, "sha256": TEXCONV_SHA256}}
    (OUT / "controller-provenance.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Imported {len(entries)} original PNGs. BC7: {len(blocks)} bytes; mean error {error:.3f}/255.")


if __name__ == "__main__":
    main()
