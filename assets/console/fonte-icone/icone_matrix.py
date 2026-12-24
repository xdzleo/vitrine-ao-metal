"""O ícone do Matrix: o M de luzes sobre uma placa quase preta.

Tudo procedural, em 2048 px. Os tamanhos pequenos do .ico (16 a 64) não são reduções: cada
célula cai em pixels inteiros, senão os vãos de um pixel virariam um borrão.
Uso: python icone_matrix.py <pasta de saída>
"""
import struct
import sys
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).parent))
import marca  # noqa: E402

N = 2048
ALTO, BAIXO = np.array([21, 32, 27], np.float32), np.array([3, 6, 5], np.float32)


def placa(n, raio=0.235, vezes=8):
    im = Image.new("L", (n * vezes, n * vezes), 0)
    ImageDraw.Draw(im).rounded_rectangle([0, 0, n * vezes - 1, n * vezes - 1], radius=raio * n * vezes, fill=255)
    return np.asarray(im.resize((n, n), Image.BOX), np.float32)


def grande():
    c, lado = N / 2, 0.64 * N
    yy, xx = np.mgrid[0:N, 0:N].astype(np.float32) / N
    img = marca.mix(ALTO, BAIXO, (yy[..., None]) ** 0.8)
    acesas, apagadas = marca.mascara((N, N), c, c, lado), marca.mascara((N, N), c, c, lado, False)
    # A luz que as acesas jogam na placa: larga, e outra rente a elas.
    img += np.exp(-(((xx - 0.5) / 0.42) ** 2 + ((yy - 0.46) / 0.40) ** 2))[..., None] * np.array([2, 26, 14], np.float32)
    img += marca.blur(acesas, 0.16 * N)[..., None] * np.array([8, 130, 68], np.float32) * 0.34
    img += marca.blur(acesas, 0.035 * N)[..., None] * np.array([30, 255, 130], np.float32) * 0.40
    img = marca.mix(img, img * 0.62 + np.array([10, 34, 22], np.float32), apagadas[..., None] * 0.9)
    cor = marca.luz((N, N), c, lado)
    # Cada luz tem o alto um pouco mais claro que o pé dela.
    for i, j, x, y, t in marca.celulas(c, c, lado):
        a, b, d, e = int(x), int(y), int(x + t) + 1, int(y + t) + 1
        f = np.linspace(1.10, 0.90, e - b, dtype=np.float32)[:, None, None]
        cor[b:e, a:d] = np.clip(cor[b:e, a:d] * f, 0, 255)
    img = marca.mix(img, cor, marca.blur(acesas, 2.0)[..., None])
    # Um fio de luz no alto da placa.
    dentro = placa(N, vezes=2) / 255.0
    desce = np.vstack([np.zeros((int(0.005 * N), N), np.float32), dentro[: N - int(0.005 * N)]])
    fio = np.clip(dentro - desce, 0, 1) * np.clip(1.15 - np.abs(xx - 0.5) / 0.44, 0, 1)
    img += marca.blur(fio, 3.0)[..., None] * np.array([90, 150, 120], np.float32) * 0.55
    return Image.fromarray(np.dstack([np.clip(img, 0, 255), dentro * 255]).astype(np.uint8), "RGBA")


# tamanho: (célula, vão, canto da célula)
PEQUENOS = {16: (2, 1, 0), 24: (3, 1, 0), 32: (4, 1, 0), 48: (6, 2, 1), 64: (8, 3, 2)}


def pequeno(n):
    c, v, r = PEQUENOS[n]
    lado = c * 5 + v * 4
    de = (n - lado + 1) // 2
    y = np.linspace(0, 1, n, dtype=np.float32)[:, None, None]
    img = np.broadcast_to(marca.mix(ALTO, BAIXO, y ** 0.8), (n, n, 3)).copy()
    im = Image.fromarray(img.astype(np.uint8), "RGB")
    d = ImageDraw.Draw(im)
    for j in range(5):
        for i in range(5):
            x0, y0 = de + i * (c + v), de + j * (c + v)
            if marca.acesa(i, j):
                cor = marca.cor_da_luz(0.10 + 0.70 * j / 4)
            elif n >= 48:
                cor = np.array([18, 40, 29])
            else:
                continue
            cx = [x0, y0, x0 + c - 1, y0 + c - 1]
            cor = tuple(int(v) for v in cor)
            d.rounded_rectangle(cx, radius=r, fill=cor) if r else d.rectangle(cx, fill=cor)
            # No pequeno, o vão entre duas acesas vizinhas fica à meia-luz: as hastes leem cheias.
            if n <= 32 and marca.acesa(i, j):
                meia = tuple(int(v * 0.52) for v in marca.cor_da_luz(0.10 + 0.70 * j / 4))
                if j < 4 and marca.acesa(i, j + 1):
                    d.rectangle([x0, y0 + c, x0 + c - 1, y0 + c + v - 1], fill=meia)
                if i < 4 and marca.acesa(i + 1, j):
                    d.rectangle([x0 + c, y0, x0 + c + v - 1, y0 + c - 1], fill=meia)
                if (i, j) in ((1, 1), (3, 1)):
                    d.rectangle([x0 + c if i == 1 else x0 - v, y0 + c, x0 + c + v - 1 if i == 1 else x0 - 1, y0 + c + v - 1], fill=meia)
    im = im.convert("RGBA")
    im.putalpha(Image.fromarray(placa(n, 0.20).astype(np.uint8), "L"))
    return im


def salvar_ico(imagens, para):
    """O .ico com um PNG por tamanho: o do Pillow reduziria todos do mesmo desenho."""
    dados = []
    for im in imagens:
        b = BytesIO()
        im.save(b, "PNG", optimize=True)
        dados.append(b.getvalue())
    em = 6 + 16 * len(dados)
    saida = struct.pack("<HHH", 0, 1, len(dados))
    for im, d in zip(imagens, dados):
        saida += struct.pack("<BBBBHHII", im.width % 256, im.height % 256, 0, 0, 1, 32, len(d), em)
        em += len(d)
    Path(para).write_bytes(saida + b"".join(dados))


if __name__ == "__main__":
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    g = grande().resize((1024, 1024), Image.LANCZOS)
    g.save(out / "brand.png", optimize=True)
    tamanhos = [pequeno(n) for n in PEQUENOS] + [g.resize((n, n), Image.LANCZOS) for n in (128, 256)]
    salvar_ico(tamanhos, out / "app.ico")
    folha = Image.new("RGB", (1024 + 60 + 600, 1104), (58, 60, 64))
    folha.paste(g, (40, 40), g)
    y = 40
    for im in tamanhos:
        zoom = im if im.width >= 128 else im.resize((min(im.width * 6, 192),) * 2, Image.NEAREST)
        folha.paste(im, (1100, y), im)
        folha.paste(zoom, (1390, y), zoom)
        y += max(im.height, zoom.height if im.width < 128 else 0) + 14
    folha.save(out / "folha.png")
