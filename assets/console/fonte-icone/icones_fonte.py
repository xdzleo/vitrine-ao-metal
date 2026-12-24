"""A fonte de pictogramas do Tungsten: `assets/console/icones/tungsten-icons.ttf`.

Os desenhos são do Phosphor Icons (MIT, https://phosphoricons.com), pacote
`@phosphor-icons/web` 2.1.2: os sólidos (Fill) para tudo o que é objeto e os de
traço grosso (Bold) para o que é só traço (setas, mais, fechar, busca). Só os
glifos da tabela abaixo entram na fonte.

CADA GLIFO FICA NO CÓDIGO QUE O SEGOE FLUENT ICONS USAVA, com as mesmas
métricas (em de 2048, ascendente 2048, descendente 0, desenho centrado no em).
Por isso `src/system_icons.rs` não muda de código nenhum, a tela mede igual, e
sem a fonte o Segoe do Windows entra no lugar com o mesmo desenho de antes.

Uso: python icones_fonte.py <pasta .../package/src do Phosphor> <saída .ttf>
     (npm pack @phosphor-icons/web@2.1.2 e extrair; precisa de fonttools)
"""
import json
import sys
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

# (constante em system_icons.rs, código, nome no Phosphor, peso)
MAPA = [
    ("LINK", 0xE71B, "link", "bold"),
    ("CLOUD", 0xE753, "cloud", "fill"),
    ("DOWNLOAD", 0xE896, "download-simple", "bold"),
    ("VOLUME", 0xE767, "speaker-high", "fill"),
    ("GAME", 0xE7FC, "game-controller", "fill"),
    ("APPS", 0xE71D, "squares-four", "fill"),
    ("ACCOUNT", 0xE77B, "user", "fill"),
    ("SETTINGS", 0xE713, "gear-six", "fill"),
    ("LIBRARY", 0xE8F1, "books", "fill"),
    ("ADD", 0xE710, "plus", "bold"),
    ("REFRESH", 0xE72C, "arrows-clockwise", "bold"),
    ("PHONE", 0xE8EA, "device-mobile", "fill"),
    ("KEY", 0xE72E, "lock", "fill"),
    ("FOLDER", 0xE8B7, "folder", "fill"),
    ("MONITOR", 0xE7F4, "monitor", "fill"),
    ("POWER", 0xE7E8, "power", "bold"),
    ("CHEVRON", 0xE76C, "caret-right", "bold"),
    ("CHECK", 0xE73E, "check", "bold"),
    ("BACK", 0xE72B, "arrow-left", "bold"),
    ("PLAY", 0xE768, "play", "fill"),
    ("RESTORE", 0xE777, "clock-counter-clockwise", "bold"),
    ("WIFI", 0xE701, "wifi-high", "bold"),
    ("SHOP", 0xE719, "shopping-bag", "fill"),
    ("HOME", 0xE80F, "house", "fill"),
    ("MUTE", 0xE74F, "speaker-slash", "fill"),
    ("CLOSE", 0xE711, "x", "bold"),
    ("CAMERA", 0xE722, "camera", "fill"),
    ("VIDEO", 0xE714, "video-camera", "fill"),
    ("STOP", 0xE71A, "stop", "fill"),
    ("SPEED", 0xEC4A, "gauge", "fill"),
    ("SEARCH", 0xE721, "magnifying-glass", "bold"),
    ("HEART", 0xEB51, "heart", "bold"),
    ("HEART_FILL", 0xEB52, "heart", "fill"),
    ("STAR", 0xE735, "star", "fill"),
    ("CALENDAR", 0xE787, "calendar-blank", "fill"),
    ("CLOCK", 0xE823, "clock", "fill"),
    ("PEOPLE", 0xE716, "users", "fill"),
    ("TAG", 0xE8EC, "tag", "fill"),
    ("COOL", 0xE9CA, "fan", "fill"),
    ("DROP", 0xEB42, "drop", "fill"),
]

EM = 2048
# O Phosphor desenha num em de 1024 com o centro em (512, 448) e ocupa uns 80%
# dele; o Segoe ocupa 94%. 1,12 deixa o sólido com o mesmo peso na tela sem
# encostar na borda da célula.
ESCALA = 2.0 * 1.12
CENTRO = (512.0, 448.0)


def carregar(src: Path, peso: str):
    arquivo = {"fill": "Phosphor-Fill.ttf", "bold": "Phosphor-Bold.ttf"}[peso]
    fonte = TTFont(src / peso / arquivo)
    sel = json.loads((src / peso / "selection.json").read_text(encoding="utf-8"))
    codigos = {ic["properties"]["name"].split(",")[0].strip(): ic["properties"]["code"] for ic in sel["icons"]}
    return fonte.getGlyphSet(), fonte.getBestCmap(), codigos


def main():
    src, saida = Path(sys.argv[1]), Path(sys.argv[2])
    pesos = {p: carregar(src, p) for p in ("fill", "bold")}
    ordem = [".notdef"]
    glifos = {".notdef": TTGlyphPen(None).glyph()}
    cmap = {}
    for constante, codigo, nome, peso in MAPA:
        conjunto, mapa, codigos = pesos[peso]
        origem = conjunto[mapa[codigos[f"{nome}-{peso}"]]]
        pena = TTGlyphPen(None)
        t = (ESCALA, 0, 0, ESCALA, EM / 2 - CENTRO[0] * ESCALA, EM / 2 - CENTRO[1] * ESCALA)
        origem.draw(TransformPen(pena, t))
        nome_glifo = constante.lower()
        ordem.append(nome_glifo)
        glifos[nome_glifo] = pena.glyph()
        cmap[codigo] = nome_glifo

    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(ordem)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glifos)
    fb.setupHorizontalMetrics({n: (EM, 0) for n in ordem})
    fb.setupHorizontalHeader(ascent=EM, descent=0, lineGap=0)
    # ulCodePageRange1 = Latin 1: o código pede a fonte com o conjunto ANSI, e sem
    # esta marca o GDI entrega outra família no lugar.
    fb.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0,
                ulCodePageRange1=1)
    fb.setupNameTable({
        "familyName": "Tungsten Icons",
        "styleName": "Regular",
        # Sem estes quatro o GDI recusa a fonte (AddFontMemResourceEx devolve nada).
        "uniqueFontIdentifier": "Tungsten Icons 1.0",
        "fullName": "Tungsten Icons",
        "psName": "TungstenIcons",
        "version": "Version 1.0",
        "copyright": "Glyphs from Phosphor Icons, Copyright (c) 2020-2021 Phosphor Icons, MIT License.",
        "licenseDescription": "MIT License",
        "licenseInfoURL": "https://github.com/phosphor-icons/web/blob/master/LICENSE",
    })
    fb.setupPost()
    # Os lados esquerdos de verdade (o construtor pôs zero).
    glyf = fb.font["glyf"]
    for n in ordem:
        g = glyf[n]
        g.recalcBounds(glyf)
        fb.font["hmtx"][n] = (EM, getattr(g, "xMin", 0) or 0)
    saida.parent.mkdir(parents=True, exist_ok=True)
    fb.save(saida)
    print("ok", saida, len(ordem) - 1, "glifos", saida.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
