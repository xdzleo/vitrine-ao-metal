"""As três camadas da marca na abertura, 1024x640, em PNG (viram BC7 no build).

- boot-metal.png: as células acesas do ícone sobre preto puro (preto = sem marca).
- boot-luz.png:   R = o halo em volta delas, G = o miolo claro de cada uma.
- boot-ordem.png: cinza = quando (0..1) cada célula acende, do meio para fora.

Quem usa é a esfera do tema Xbox (`desenhar_esfera`, em `src/abertura.rs`). A intro do tema
Matrix desenha as mesmas células uma a uma, sem textura (`src/matrix_intro.rs`).
Uso: python abertura_camadas.py <pasta de saída>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
import marca  # noqa: E402

OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)
W, H = 2048, 1280          # desenhado em 2x
OW, OH = 1024, 640
cx, cy, lado = W / 2, H * 0.487, H * 0.60

acesas = marca.mascara((H, W), cx, cy, lado)
corpo = marca.luz((H, W), cy, lado) * marca.blur(acesas, 1.5)[..., None]
halo = np.clip(marca.blur(acesas, 0.10 * H) * 0.9 + marca.blur(acesas, 0.03 * H) * 0.5, 0, 1)
miolo = np.clip(marca.blur(acesas, 0.05 * H) * 1.5 - 0.6, 0, 1) * acesas

ordem = np.ones((H, W), np.float32)
for i, j, x, y, c in marca.celulas(cx, cy, lado):
    v = np.hypot(i - 2, j - 2) / np.hypot(2, 2)
    m = c * marca.VAO / 2 + 1
    ordem[int(y - m):int(y + c + m), int(x - m):int(x + c + m)] = 0.04 + 0.92 * v


def salvar(dados, nome):
    im = Image.fromarray(np.clip(dados, 0, 255).astype(np.uint8), "RGB")
    im.resize((OW, OH), Image.LANCZOS).save(OUT / nome, optimize=True)


salvar(corpo, "boot-metal.png")
salvar(np.dstack([halo * 255, miolo * 255, np.zeros_like(halo)]), "boot-luz.png")
salvar(np.repeat((ordem * 255)[..., None], 3, 2), "boot-ordem.png")
