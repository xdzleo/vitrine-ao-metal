# Achievement notification artwork

The standard Hydra notification layout, trophy and ellipse artwork come from
the user's `xdzleo/Hydra-xbox-steam` repository, based on Hydra by Los Broxas.
The original MIT notice is included in `Hydra-MIT.txt`. Source file hashes are
recorded in `provenance.json`; originals remain in the source repository.

The Xbox mark in that repository comes from Font Awesome Free, licensed
CC BY 4.0: https://fontawesome.com/license/free and
https://creativecommons.org/licenses/by/4.0/. Xbox is a Microsoft trademark.
SVGs are rasterized and the atlas is compressed to premultiplied BC7; these
transport conversions do not establish ownership or endorsement.

Noto Sans Regular and Bold are provided under the SIL Open Font License 1.1
in `NotoSans-OFL.txt`. The original WOFF2 files from Hydra's Fontsource package
were converted to TTF without changing glyphs. Fonts are registered privately
inside the process, without changing Windows' installed fonts.

Achievement photographs are retrieved from the game's actual Steam/Xbox
metadata at runtime. They belong to their respective publishers; no sample
achievement photograph is bundled as a substitute.

The console-style figures (cup with star, laurels, diamond, Xbox 360 sphere and
light ring, gold cup, sparkle, confetti and light beam) were drawn for this
project in `scripts/prancha-notificacoes.py`, which composes them with the three
Hydra cells kept in `notification-art-hydra.png`. No image was copied from a
console. The styles named after Xbox, PlayStation and Steam imitate the look of
their notifications; those names and marks belong to Microsoft, Sony and Valve,
who have no part in this project.
