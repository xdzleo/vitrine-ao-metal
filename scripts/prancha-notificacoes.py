"""A prancha de figuras das notificacoes de conquista (1024x256, 8x2 casas de 128 px).

As tres primeiras casas sao as de sempre (`notification-art.png`, do Hydra); as outras sao
desenhadas aqui, em SVG. O Edge transforma em PNG, e o teste ignorado
`grava_a_prancha_das_notificacoes` (toast_estilos.rs) comprime em BC7:

    python scripts/prancha-notificacoes.py
    cargo test --bin vitrine -- --ignored grava_a_prancha_das_notificacoes
"""
import base64, math, os, re, struct, subprocess, tempfile, time
from pathlib import Path
R = Path(__file__).resolve().parents[1]; N = R / 'assets/notifications'

def folha(cx, cy, ang, c, l, cor):
    return f'<path transform="translate({cx:.2f} {cy:.2f}) rotate({ang:.1f})" d="M0 0 Q{l:.1f} {-c*.45:.1f} 0 {-c:.1f} Q{-l:.1f} {-c*.45:.1f} 0 0Z" fill="{cor}"/>'

def louros(cor):
    s = ''
    # Dois ramos que se cruzam embaixo e sobem acompanhando o circulo (raio 51 na casa).
    for lado in (1, -1):
        for i, g in enumerate((7, 25, 43, 60)):
            a = math.radians(90 - lado * g); x, y = 64 + 51 * math.cos(a), 64 + 51 * math.sin(a)
            c = 25 - i * 2
            tang = lado * (90 - g)
            s += folha(x, y, tang - lado * 34, c, 8.5 - i * .7, cor)
            if i: s += folha(x, y, tang + lado * 30, c * .82, 7 - i * .6, cor)
        pts = ' '.join(f'{64+51*math.cos(math.radians(90-lado*g)):.1f},{64+51*math.sin(math.radians(90-lado*g)):.1f}' for g in range(0, 62, 5))
        s += f'<polyline points="{pts}" fill="none" stroke="{cor}" stroke-width="1.8" stroke-linecap="round"/>'
    return s

def estrela(cx, cy, r, q=.4, n=5):
    p = []
    for i in range(n * 2):
        a = math.radians(-90 + i * 180 / n); k = r if i % 2 == 0 else r * q
        p.append(f'{cx+k*math.cos(a):.2f},{cy+k*math.sin(a):.2f}')
    return ' '.join(p)

def taca(claro, escuro, furo=True):
    corpo = 'M40 26H88V48C88 70 79 80 64 80C49 80 40 70 40 48Z'
    return f'''<mask id="furo"><rect width="128" height="128" fill="#fff"/>{f'<polygon points="{estrela(64,49,12.5)}" fill="#000"/>' if furo else ''}</mask>
    <g mask="url(#furo)"><path d="M41 33H27V42C27 56 34 63 46 64M87 33H101V42C101 56 94 63 82 64" fill="none" stroke="{claro}" stroke-width="6.5"/>
    <path d="{corpo}" fill="{claro}"/><path d="M64 26H88V48C88 70 79 80 64 80Z" fill="{escuro}"/>
    <path d="M59 78H69V92H59Z" fill="{claro}"/><path d="M64 78H69V92H64Z" fill="{escuro}"/>
    <path d="M45 104C45 95 50 91 57 91H71C78 91 83 95 83 104Z" fill="{claro}"/><path d="M64 91H71C78 91 83 95 83 104H64Z" fill="{escuro}"/></g>'''

def diamante(c):
    # mesa, coroa e pavilhao: seis facetas, a luz vem da esquerda de cima.
    f = [('42,30 86,30 78,48 50,48', c[0]), ('42,30 50,48 20,50', c[1]), ('86,30 108,50 78,48', c[2]),
         ('20,50 50,48 64,104', c[3]), ('50,48 78,48 64,104', c[4]), ('78,48 108,50 64,104', c[5])]
    s = ''.join(f'<polygon points="{p}" fill="{k}"/>' for p, k in f)
    return s + '<path d="M42 30H86L108 50L64 104L20 50ZM20 50L50 48L42 30M50 48L64 104L78 48L108 50M50 48H78L86 30" fill="none" stroke="#fff" stroke-opacity=".75" stroke-width="1.6" stroke-linejoin="round"/>'

def xbox(attr):
    d = re.search(r'\bd="([^"]+)"', (N / 'originals/xbox.svg').read_text(encoding='utf-8'))[1]
    return f'<g transform="translate(5.5 5.5) scale(.2285)"><path d="{d}" {attr}/></g>'

def setor(cor, r1=47, r2=61, folga=5.5):
    a, b = math.radians(180 + folga), math.radians(270 - folga)
    p = lambda r, t: f'{64+r*math.cos(t):.2f} {64+r*math.sin(t):.2f}'
    return f'<path d="M{p(r2,a)}A{r2} {r2} 0 0 1 {p(r2,b)}L{p(r1,b)}A{r1} {r1} 0 0 0 {p(r1,a)}Z" fill="{cor}"/>'

def confetes():
    s = ''
    for i, cor in enumerate(('#ff5a5f', '#ffc83d', '#3ddc97', '#4aa8ff')):
        for j, g in enumerate((0, 35, 75, 125)):
            s += f'<rect x="-4.5" y="-8" width="9" height="16" rx="1.5" fill="{cor}" transform="translate({16+32*j} {16+32*i}) rotate({g})"/>'
    return s

velha = base64.b64encode((N / 'notification-art-hydra.png').read_bytes()).decode()
casas = {
    3: taca('#ffffff', '#cfd4d8'),
    5: diamante(('#f4f1ff', '#c9c4ff', '#b4adff', '#9d96ff', '#6f66f0', '#e4e1ff')),
    6: louros('#a6f3a9'), 7: louros('#cfc8ff'),
    8: '<circle cx="64" cy="64" r="60" fill="url(#verde)"/>' + xbox('fill="url(#prata)"') + '<circle cx="64" cy="64" r="59" fill="none" stroke="#5b6166" stroke-width="2"/><ellipse cx="64" cy="33" rx="42" ry="24" fill="url(#gloss)"/>',
    9: '<g filter="url(#aceso)">' + setor('#8dff2a') + '</g>' + setor('url(#led)'),
    10: setor('#6d7276'),
    11: '''<g stroke-linejoin="round"><path d="M36 30H20C20 52 28 64 48 66M92 30H108C108 52 100 64 80 66" fill="none" stroke="url(#ouro)" stroke-width="7"/>
      <path d="M34 20H94C94 54 84 74 70 80V92C80 93 86 98 87 107H41C42 98 48 93 58 92V80C44 74 34 54 34 20Z" fill="url(#ouro)"/>
      <path d="M44 27H54C54 50 57 64 62 72C50 66 44 48 44 27Z" fill="#fff" fill-opacity=".5"/></g>''',
    12: '<path filter="url(#halo)" d="M64 8Q66 62 120 64Q66 66 64 120Q62 66 8 64Q62 62 64 8Z" fill="#fff"/><path d="M64 14Q65.500 62.500 114 64Q65.500 65.500 64 114Q62.500 65.500 14 64Q62.500 62.500 64 14Z" fill="#fff"/>',
    13: confetes(),
    14: '<path d="M0 0H128L74 128H54Z" fill="url(#cone)"/>',
}
g = ''.join(f'<svg x="{(i%8)*128}" y="{(i//8)*128}" width="128" height="128" viewBox="0 0 128 128">{c}</svg>' for i, c in casas.items())
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="256"><defs>
<radialGradient id="verde" cx=".5" cy=".55" r=".6"><stop offset="0" stop-color="#e9ff9c"/><stop offset=".45" stop-color="#9be12c"/><stop offset="1" stop-color="#3f8f00"/></radialGradient>
<radialGradient id="prata" gradientUnits="userSpaceOnUse" cx="190" cy="120" r="430"><stop offset="0" stop-color="#ffffff"/><stop offset=".45" stop-color="#d3d7da"/><stop offset="1" stop-color="#7b8287"/></radialGradient>
<linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".75"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
<radialGradient id="led" gradientUnits="userSpaceOnUse" cx="64" cy="64" r="61"><stop offset=".77" stop-color="#5fd400"/><stop offset=".9" stop-color="#d8ff8a"/><stop offset="1" stop-color="#6fe000"/></radialGradient>
<linearGradient id="ouro" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff0b8"/><stop offset=".45" stop-color="#e9b949"/><stop offset="1" stop-color="#a86f17"/></linearGradient>
<linearGradient id="cone" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#46e6ff" stop-opacity="0"/><stop offset="1" stop-color="#8ff2ff" stop-opacity=".75"/></linearGradient>
<filter id="aceso" x="-.3" y="-.3" width="1.6" height="1.6"><feGaussianBlur stdDeviation="3"/></filter>
<filter id="halo" x="-.3" y="-.3" width="1.6" height="1.6"><feGaussianBlur stdDeviation="4"/></filter></defs>
<image href="data:image/png;base64,{velha}" width="512" height="256"/>{g}</svg>'''
(N / 'notification-art.svg').write_text(svg, encoding='utf-8')
edge = next(p for p in (Path(os.environ.get(v, 'C:/')) / 'Microsoft/Edge/Application/msedge.exe' for v in ('ProgramFiles(x86)', 'ProgramFiles')) if p.is_file())
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
    html = Path(t) / 'p.html'; html.write_text(f'<style>*{{margin:0}}svg{{display:block}}</style>{svg}', encoding='utf-8')
    foto = Path(t) / 'p.png'
    subprocess.run([str(edge), '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1', f'--user-data-dir={Path(t).as_posix()}/perfil',
        '--default-background-color=00000000', '--window-size=1024,256', f'--screenshot={foto.as_posix()}', html.as_uri()], check=True, capture_output=True, timeout=90)
    # O processo que volta nem sempre e o que grava: espera a foto ficar pronta.
    for _ in range(100):
        if foto.is_file() and foto.read_bytes()[-8:-4] == b'IEND': break
        time.sleep(.2)
    dados = foto.read_bytes(); assert struct.unpack('>II', dados[16:24]) == (1024, 256), 'tamanho errado'
    (N / 'notification-art.png').write_bytes(dados)
print('ok', (N / 'notification-art.png').stat().st_size)
