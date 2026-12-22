"""Grava os estilos do Rune para a vitrine de Configurações → Notificações.

    cd helpers/vitrine_toast && cargo build --release
    python scripts/gravar-galeria.py <vitrine_toast.exe> [pasta de trabalho]

Cada estilo sai quadro a quadro do próprio ajudante, sem abrir janela, por cima do mesmo
fundo dos cartões da vitrine (`FUNDO`, em src/galeria_avisos.rs), e os oito viram um vídeo
mudo de 1280x720: duas colunas, quatro linhas, na ordem de `Estilo::TODOS`. Precisa do
ffmpeg no PATH e do Pillow.
"""
import os
import pathlib
import re
import subprocess
import sys
import tempfile

from PIL import Image

RAIZ = pathlib.Path(__file__).resolve().parent.parent
FPS = 30
VOLTA = 5.8  # a duração do ajudante (5,2 s) e a pausa da vitrine
JANELA = (440, 170)
ESCALA = 3
PALCO = (346, 126)
CASA = (640, 180)


def main():
    exe = pathlib.Path(sys.argv[1]).resolve()
    pasta = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp())
    fonte = (RAIZ / "src/galeria_avisos.rs").read_text(encoding="utf-8")
    cores = [tuple(bytes.fromhex(h)) for h in re.search(r"const FUNDO.*?rgb_de\(0x(\w+)\), rgb_de\(0x(\w+)\)", fonte).groups()]
    estilos = (RAIZ / "src/toast_estilos.rs").read_text(encoding="utf-8")
    ordem = re.search(r"const TODOS.*?\];", estilos, re.S).group(0)
    nomes = [n.lower() for n in re.findall(r"Estilo::Rune(\w+)", ordem)]
    assert len(nomes) == 8, nomes

    fundo = Image.new("RGB", (JANELA[0] * ESCALA, 1))
    for x in range(fundo.width):
        k = (x + 0.5) / fundo.width
        fundo.putpixel((x, 0), tuple(round(a + (b - a) * k) for a, b in zip(*cores)))
    fundo = fundo.resize((JANELA[0] * ESCALA, JANELA[1] * ESCALA))
    pasta.mkdir(parents=True, exist_ok=True)
    fundo.save(pasta / "fundo.png")

    total = round(VOLTA * FPS)
    for nome in nomes:
        (pasta / nome).mkdir(exist_ok=True)
        subprocess.run([exe, "--estilo", nome, "--titulo", "Primeira vitória",
                        "--descricao", "Assim o Tungsten avisa uma conquista nova.",
                        "--pontos", "25", "--xbox", "1", "--fundo", pasta / "fundo.png",
                        "--frames", str(total), "--fps", str(FPS), "--start", "0",
                        "--scale", str(ESCALA), "--out", pasta / nome], check=True, stderr=subprocess.DEVNULL,
                       # A placa de baixo consumo: a gravação não disputa com quem usa a grande.
                       env={**os.environ, "WGPU_POWER_PREF": "low"})

    # O pedaço da janela com a proporção do palco, sem a folga de cima.
    alto = JANELA[0] * PALCO[1] / PALCO[0]
    corte = tuple(round(v * ESCALA) for v in (0, JANELA[1] - alto, JANELA[0], JANELA[1]))
    saida = RAIZ / "assets/notifications/galeria-rune.mp4"
    ff = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1280x720",
                           "-r", str(FPS), "-i", "-", "-an",
                           "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
                           "-c:v", "libx264", "-preset", "veryslow", "-crf", "16", "-profile:v", "high", "-bf", "0",
                           "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
                           "-movflags", "+faststart", saida], stdin=subprocess.PIPE)
    for q in range(total):
        folha = Image.new("RGB", (1280, 720))
        for i, nome in enumerate(nomes):
            # Cada um num ponto da volta, e todos inteiros na tela no primeiro quadro (é o que
            # fica à vista com as animações desligadas).
            n = (q + round((2.2 + 0.25 * i) * FPS)) % total
            im = Image.open(pasta / nome / f"frame_{n:04d}.png").convert("RGB").crop(corte)
            folha.paste(im.resize(CASA, Image.LANCZOS), (i % 2 * CASA[0], i // 2 * CASA[1]))
        if q == 0:
            folha.save(pasta / "folha.png")
        ff.stdin.write(folha.tobytes())
    ff.stdin.close()
    if ff.wait():
        raise SystemExit("ffmpeg falhou")
    print(saida, saida.stat().st_size)


main()
