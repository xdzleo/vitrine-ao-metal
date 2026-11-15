"""O ícone do Tungsten: um W grosso em brasa sobre uma placa quase preta.

Chapado de propósito: sem metal escovado, sem relevo, sem fio fino. O que
sobra é uma forma só, que lê igual em 16 px e em 1024 px.

Tudo procedural, em 2048 px, reduzido para 1024. Os tamanhos pequenos do .ico
(16, 24, 32) são desenhados à parte, com o W maior e mais grosso.
Uso: python icone_tungsten.py <pasta de saída>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).parent))
import marca  # noqa: E402

OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)
N = 2048


def desenhar(escala=1.0, traco=1.0, clarao=1.0):
    yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)
    cx, cy = 0.5 * N, 0.492 * N

    # A placa: canto bem redondo, do grafite ao preto.
    im = Image.new("L", (N, N), 0)
    ImageDraw.Draw(im).rounded_rectangle([0, 0, N - 1, N - 1], radius=0.235 * N, fill=255)
    placa = marca.blur(np.asarray(im, np.float32) / 255.0, 2.0)
    t = (yy / N)[..., None]
    img = marca.mix(np.array([30, 31, 38], np.float32), np.array([8, 8, 11], np.float32), t ** 0.85)

    w, topo, pe, _ = marca.mascara((N, N), cx, cy, N, escala, traco)

    # O calor que o W joga na placa: um clarão largo e um halo rente à forma.
    rr = np.sqrt(((xx - cx) / N) ** 2 + ((yy - cy * 1.04) / N) ** 2)
    img += np.exp(-(rr / 0.36) ** 2)[..., None] * np.array([120, 40, 6], np.float32) * 0.55 * clarao
    halo = marca.blur(w, 0.11 * N)
    img += halo[..., None] * np.array([255, 96, 16], np.float32) * 0.50 * clarao
    rente = marca.blur(w, 0.028 * N)
    img += rente[..., None] * np.array([255, 120, 30], np.float32) * 0.35 * clarao

    # Uma luz fina no alto da placa.
    borda = np.clip(1.0 - np.abs(yy - 0.004 * N) / (0.003 * N), 0, 1) * np.clip(1 - np.abs(xx / N - 0.5) / 0.34, 0, 1)
    img += borda[..., None] * 26.0

    img = marca.mix(img, marca.brasa((N, N), topo, pe), w[..., None])
    img = np.clip(img, 0, 255)
    return Image.fromarray(np.dstack([img, placa * 255]).astype(np.uint8), "RGBA")


grande = desenhar().resize((1024, 1024), Image.LANCZOS)
pequeno = desenhar(escala=1.14, traco=1.10, clarao=0.7).resize((1024, 1024), Image.LANCZOS)
grande.save(OUT / "tungsten-1024.png")
grande.save(OUT / "brand.png")

# O .ico: cada tamanho reduzido do desenho certo para ele.
quadros = [(pequeno if s <= 32 else grande).resize((s, s), Image.LANCZOS) for s in (16, 24, 32, 48, 64, 128, 256)]
quadros[-1].save(OUT / "app.ico", format="ICO", append_images=quadros[:-1],
                 sizes=[(q.width, q.height) for q in quadros])

# Folha de conferência: o grande e os pequenos, em fundo escuro e claro.
folha = Image.new("RGBA", (1024 + 40 + 256 + 40 + 256 + 40, 1024), (32, 34, 40, 255))
ImageDraw.Draw(folha).rectangle([1024 + 40 + 256 + 20, 0, folha.width, 1024], fill=(236, 238, 242, 255))
folha.alpha_composite(grande, (0, 0))
for coluna in (1064, 1064 + 256 + 40):
    y = 0
    for q in reversed(quadros):
        folha.alpha_composite(q, (coluna, y))
        y += q.height + 24
folha.save(OUT / "folha.png")
print("ok", OUT)
