"""Tungsten: o W usinado em metal escuro com um filamento incandescente.

Tudo procedural, em 2048 px, reduzido para 1024 (e o .ico em 7 tamanhos).
Uso: python icone_tungsten.py <pasta de saída>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)
N = 2048
rng = np.random.default_rng(26)  # 26: não é o número do tungstênio (74), é o do ferro. Ferrugem.


def blur(a, r):
    """Desfoque gaussiano de um campo float 0..1 (via Pillow, modo F)."""
    from scipy.ndimage import gaussian_filter
    return gaussian_filter(a.astype(np.float32), sigma=r / 2.0, mode="nearest")


def mask_from(draw_fn):
    im = Image.new("L", (N, N), 0)
    draw_fn(ImageDraw.Draw(im))
    return np.asarray(im, dtype=np.float32) / 255.0


def mix(a, b, t):
    return a + (b - a) * t


yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)

# ---------------------------------------------------------------- a placa
R = 0.225 * N
tile = mask_from(lambda d: d.rounded_rectangle([0, 0, N - 1, N - 1], radius=R, fill=255))

top = np.array([24, 27, 34], np.float32)
bot = np.array([7, 8, 11], np.float32)
t = (yy / N)[..., None]
bg = mix(top, bot, t ** 0.9)

# Metal escovado: riscos horizontais (ruído esticado na horizontal).
streak = rng.normal(0, 1, (N, N)).astype(np.float32)
from scipy.ndimage import gaussian_filter1d
streak = gaussian_filter1d(streak, sigma=N * 0.04, axis=1, mode="wrap")
streak = gaussian_filter1d(streak, sigma=0.6, axis=0)
streak = streak / (np.abs(streak).max() + 1e-6)
bg += streak[..., None] * 5.0

# Vinheta e o calor do filamento refletido na placa.
cx, cy = 0.5 * N, 0.53 * N
rr = np.sqrt(((xx - cx) / N) ** 2 + ((yy - cy) / N) ** 2)
bg *= (1.0 - 0.55 * np.clip(rr / 0.75, 0, 1) ** 2)[..., None]
warm = np.exp(-(rr / 0.30) ** 2)[..., None]
bg += warm * np.array([70, 26, 4], np.float32) * 0.55

# Aro: luz fina no alto, sombra embaixo.
from scipy.ndimage import distance_transform_edt
dt_tile = distance_transform_edt(np.pad(tile > 0.5, 2))[2:-2, 2:-2].astype(np.float32)
edge = np.clip(1.0 - np.abs(dt_tile - 0.006 * N) / (0.0035 * N), 0, 1)
bg += (edge * (0.35 + 0.65 * np.clip(1.0 - yy / N * 1.6, 0, 1)))[..., None] * 30.0

# ---------------------------------------------------------------- o W
w, h, th = 0.305 * N, 0.205 * N, 0.092 * N
P = np.array([(-1, -1), (-0.5, 1), (0, -0.30), (0.5, 1), (1, -1)], np.float32)
P = np.stack([cx + P[:, 0] * w, cy + P[:, 1] * h], 1)
# As pontas de cima se estendem para cima e são cortadas retas depois.
d0 = P[0] - P[1]; d0 /= np.linalg.norm(d0)
d4 = P[4] - P[3]; d4 /= np.linalg.norm(d4)
pts = np.vstack([P[0] + d0 * th * 1.5, P[1:4], P[4] + d4 * th * 1.5])


def offset_poly(pts, half):
    """Contorno de uma polilinha grossa com junções em meia-esquadria."""
    def normal(a, b):
        d = b - a; d /= np.linalg.norm(d)
        return np.array([-d[1], d[0]])
    left, right = [], []
    n = len(pts)
    for i in range(n):
        if i == 0:
            nn = normal(pts[0], pts[1]); left.append(pts[0] + nn * half); right.append(pts[0] - nn * half); continue
        if i == n - 1:
            nn = normal(pts[-2], pts[-1]); left.append(pts[-1] + nn * half); right.append(pts[-1] - nn * half); continue
        n1, n2 = normal(pts[i - 1], pts[i]), normal(pts[i], pts[i + 1])
        m = n1 + n2; m /= np.linalg.norm(m)
        k = half / max(np.dot(m, n1), 0.2)
        left.append(pts[i] + m * k); right.append(pts[i] - m * k)
    return [tuple(p) for p in left] + [tuple(p) for p in reversed(right)]


poly = offset_poly(pts, th / 2)
wmask = mask_from(lambda d: d.polygon(poly, fill=255))
y_top, y_bot = cy - h, cy + h + th * 0.42
wmask *= ((yy >= y_top) & (yy <= y_bot)).astype(np.float32)
wmask = blur(wmask, 1.0)  # antisserrilhado depois do corte

# Relevo: a altura é a máscara desfocada; a luz vem do alto à esquerda.
bevel = 0.014 * N
dist = distance_transform_edt(wmask > 0.5).astype(np.float32)
height = blur(np.clip(dist / bevel, 0, 1), 1.5)
gy, gx = np.gradient(height * bevel * 0.9)
nz = np.ones_like(gx)
nrm = np.sqrt(gx ** 2 + gy ** 2 + nz ** 2)
L = np.array([-0.45, -0.75, 0.55]); L /= np.linalg.norm(L)
diff = np.clip((gx * -L[0] * -1 + gy * -L[1] * -1 + nz * L[2]) / nrm, 0, 1)
diff = np.clip((-gx * L[0] - gy * L[1] + nz * L[2]) / nrm, 0, 1)
spec = diff ** 40
chanfro = np.clip(1.0 - dist / bevel, 0, 1) * (wmask > 0.5)

steel_top = np.array([150, 156, 168], np.float32)
steel_bot = np.array([46, 50, 60], np.float32)
tw = np.clip((yy - y_top) / (y_bot - y_top), 0, 1)[..., None]
steel = mix(steel_top, steel_bot, tw ** 0.8)
# Faixa de brilho diagonal, como metal torneado.
band = np.exp(-(((xx - yy * 0.55) / N - 0.17) / 0.06) ** 2)[..., None]
face = steel * 0.82 + band * 34 + streak[..., None] * 16.0
lado = steel * (0.25 + 1.25 * diff[..., None]) + spec[..., None] * 170
steel = mix(face, lado, chanfro[..., None])
# O calor do filamento esquenta só um pouco o metal perto dele.
steel += warm * np.array([30, 10, 0], np.float32) * 0.5

# Sombra do W na placa.
shadow = blur(np.roll(wmask, int(0.018 * N), axis=0), 0.02 * N)
img = bg * (1 - 0.65 * shadow[..., None])
img = mix(img, steel, wmask[..., None])

# ---------------------------------------------------------------- o filamento
fil_pts = np.vstack([P[0] + (P[1] - P[0]) * 0.07, P[1:4], P[4] + (P[3] - P[4]) * 0.07])
fil_pts[1, 1] -= th * 0.02
fil_pts[3, 1] -= th * 0.02
fl = [tuple(p) for p in fil_pts]


def line_mask(width):
    return mask_from(lambda d: d.line(fl, fill=255, width=int(width), joint="curve"))


groove = blur(line_mask(0.030 * N), 0.004 * N) * wmask
img = mix(img, np.array([18, 9, 4], np.float32), groove[..., None] * 0.92)
core = blur(line_mask(0.0105 * N), 0.0025 * N)
glow1 = blur(line_mask(0.022 * N), 0.012 * N)
glow2 = blur(line_mask(0.04 * N), 0.05 * N)
img += (glow2 * (1 - 0.75 * wmask))[..., None] * np.array([255, 92, 12], np.float32) * 0.85
img += (glow1 * (1 - 0.35 * wmask))[..., None] * np.array([255, 130, 34], np.float32) * 0.95
img = mix(img, np.array([255, 236, 196], np.float32), np.clip(core * 1.15, 0, 1)[..., None])

# ---------------------------------------------------------------- saída
img = np.clip(img, 0, 255)
rgba = np.dstack([img, tile * 255]).astype(np.uint8)
big = Image.fromarray(rgba, "RGBA")
icon = big.resize((1024, 1024), Image.LANCZOS)
icon.save(OUT / "tungsten-1024.png")
icon.save(OUT / "brand.png")
icon.save(OUT / "app.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
for s in (256, 64, 32):
    icon.resize((s, s), Image.LANCZOS).save(OUT / f"tungsten-{s}.png")
# Folha de conferência: grande e os tamanhos pequenos lado a lado, em fundo claro e escuro.
sheet = Image.new("RGBA", (1024 + 40 + 256 + 40, 1024), (32, 34, 40, 255))
sheet.alpha_composite(icon, (0, 0))
y = 0
for s in (256, 64, 32, 16):
    sm = icon.resize((s, s), Image.LANCZOS)
    sheet.alpha_composite(sm, (1064, y))
    y += s + 40
sheet.save(OUT / "folha.png")
print("ok", OUT)
