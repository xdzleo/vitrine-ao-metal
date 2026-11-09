"""As três camadas da abertura do Tungsten, 1024x640, em PNG (viram BC7 no build).

- boot-metal.png: o W de metal usinado sobre preto puro (preto = sem metal).
- boot-luz.png:   R = halo do filamento, G = núcleo branco.
- boot-ordem.png: cinza = em que ponto do filamento (0..1) cada pixel acende.

Imprime também o caminho do filamento normalizado, para a ponta acesa no Rust.
Uso: python abertura_camadas.py <pasta de saída>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, gaussian_filter, gaussian_filter1d

OUT = Path(sys.argv[1]); OUT.mkdir(parents=True, exist_ok=True)
W, H = 2048, 1280          # desenhado em 2x
OW, OH = 1024, 640
rng = np.random.default_rng(26)


def blur(a, r):
    return gaussian_filter(a.astype(np.float32), sigma=r / 2.0, mode="nearest")


def mask_from(fn):
    im = Image.new("L", (W, H), 0); fn(ImageDraw.Draw(im))
    return np.asarray(im, dtype=np.float32) / 255.0


def mix(a, b, t):
    return a + (b - a) * t


yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
S = 2048.0                 # mesma escala do ícone (as proporções do W são as mesmas)
cx, cy = W / 2, H * 0.47
w, h, th = 0.305 * S * 0.98, 0.205 * S * 0.98, 0.092 * S * 0.98

P = np.array([(-1, -1), (-0.5, 1), (0, -0.30), (0.5, 1), (1, -1)], np.float32)
P = np.stack([cx + P[:, 0] * w, cy + P[:, 1] * h], 1)
d0 = P[0] - P[1]; d0 /= np.linalg.norm(d0)
d4 = P[4] - P[3]; d4 /= np.linalg.norm(d4)
pts = np.vstack([P[0] + d0 * th * 1.5, P[1:4], P[4] + d4 * th * 1.5])


def offset_poly(pts, half):
    def normal(a, b):
        d = b - a; d /= np.linalg.norm(d); return np.array([-d[1], d[0]])
    left, right = [], []
    n = len(pts)
    for i in range(n):
        if i in (0, n - 1):
            nn = normal(pts[0], pts[1]) if i == 0 else normal(pts[-2], pts[-1])
            left.append(pts[i] + nn * half); right.append(pts[i] - nn * half); continue
        n1, n2 = normal(pts[i - 1], pts[i]), normal(pts[i], pts[i + 1])
        m = n1 + n2; m /= np.linalg.norm(m)
        k = half / max(np.dot(m, n1), 0.2)
        left.append(pts[i] + m * k); right.append(pts[i] - m * k)
    return [tuple(p) for p in left] + [tuple(p) for p in reversed(right)]


wmask = mask_from(lambda d: d.polygon(offset_poly(pts, th / 2), fill=255))
y_top, y_bot = cy - h, cy + h + th * 0.42
wmask *= ((yy >= y_top) & (yy <= y_bot)).astype(np.float32)
wmask = blur(wmask, 1.0)

# ---- metal (o mesmo acabamento do ícone, sem o calor da brasa: ele vem do shader)
streak = rng.normal(0, 1, (H, W)).astype(np.float32)
streak = gaussian_filter1d(streak, sigma=S * 0.04, axis=1, mode="wrap")
streak = gaussian_filter1d(streak, sigma=0.6, axis=0)
streak /= np.abs(streak).max() + 1e-6
bevel = 0.014 * S
dist = distance_transform_edt(np.pad(wmask > 0.5, 2))[2:-2, 2:-2].astype(np.float32)
height = blur(np.clip(dist / bevel, 0, 1), 1.5)
gy, gx = np.gradient(height * bevel * 0.9)
nz = np.ones_like(gx); nrm = np.sqrt(gx ** 2 + gy ** 2 + nz ** 2)
L = np.array([-0.45, -0.75, 0.55]); L /= np.linalg.norm(L)
diff = np.clip((-gx * L[0] - gy * L[1] + nz * L[2]) / nrm, 0, 1)
spec = diff ** 40
chanfro = np.clip(1.0 - dist / bevel, 0, 1) * (wmask > 0.5)
tw = np.clip((yy - y_top) / (y_bot - y_top), 0, 1)[..., None]
steel = mix(np.array([150, 156, 168], np.float32), np.array([46, 50, 60], np.float32), tw ** 0.8)
face = steel * 0.82 + streak[..., None] * 16.0
lado = steel * (0.25 + 1.25 * diff[..., None]) + spec[..., None] * 170
steel = mix(face, lado, chanfro[..., None])

# ---- o filamento
fil = np.vstack([P[0] + (P[1] - P[0]) * 0.07, P[1:4], P[4] + (P[3] - P[4]) * 0.07])
fil[1, 1] -= th * 0.02; fil[3, 1] -= th * 0.02
fl = [tuple(p) for p in fil]


def line_mask(width):
    return mask_from(lambda d: d.line(fl, fill=255, width=int(width), joint="curve"))


groove = blur(line_mask(0.030 * S), 0.004 * S) * wmask
metal = mix(steel, np.array([18, 9, 4], np.float32), groove[..., None] * 0.92)
metal = np.clip(metal * wmask[..., None], 0, 255)

core = np.clip(blur(line_mask(0.0105 * S), 0.0025 * S) * 1.15, 0, 1)
halo = blur(line_mask(0.022 * S), 0.012 * S) * 0.95 * (1 - 0.35 * wmask) \
     + blur(line_mask(0.04 * S), 0.05 * S) * 0.85 * (1 - 0.75 * wmask)
halo = np.clip(halo, 0, 1)

# ---- a ordem: o comprimento do filamento até o ponto mais próximo, de 0 a 1
seg = np.linalg.norm(np.diff(fil, axis=0), axis=1)
acum = np.concatenate([[0], np.cumsum(seg)]); total = acum[-1]
ordem_px = np.full((H, W), -1.0, np.float32)
for i in range(len(seg)):
    n = int(seg[i] * 2) + 2
    for k in range(n):
        f = k / (n - 1)
        x, y = fil[i] + (fil[i + 1] - fil[i]) * f
        xi, yi = int(round(x)), int(round(y))
        if 0 <= xi < W and 0 <= yi < H:
            ordem_px[yi, xi] = (acum[i] + seg[i] * f) / total
_, (iy, ix) = distance_transform_edt(ordem_px < 0, return_indices=True)
ordem = ordem_px[iy, ix]


def save(arr, name, mode="RGB"):
    im = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode)
    im.resize((OW, OH), Image.LANCZOS).save(OUT / name)


save(metal, "boot-metal.png")
save(np.dstack([halo * 255, core * 255, np.zeros_like(core)]), "boot-luz.png")
save(np.dstack([ordem * 255] * 3), "boot-ordem.png")

# O caminho, em coordenadas da textura (0..1), e onde cada canto cai no comprimento.
norm = [(round(float(x / W), 4), round(float(y / H), 4)) for x, y in fil]
print("CAMINHO", norm)
print("ACUM", [round(float(a / total), 4) for a in acum])

# Prévia: tudo aceso sobre preto, como no fim da animação.
m = np.asarray(Image.open(OUT / "boot-metal.png"), np.float32)
l = np.asarray(Image.open(OUT / "boot-luz.png"), np.float32) / 255
fio = l[..., :1] * np.array([255, 92, 15]) * 1.6 + l[..., 1:2] * np.array([255, 235, 200]) * 1.4
Image.fromarray(np.clip(m + fio, 0, 255).astype(np.uint8)).save(OUT / "previa.png")
print("ok")
