# Arte do console

Fundo e símbolos originais criados com a ferramenta integrada ChatGPT Images
(`image_gen`), em 7 de setembro de 2026. Não são capturas de outro dashboard.
Os textos, botões, bordas e indicadores de foco são desenhados pelo aplicativo,
para permanecerem legíveis e responderem à navegação em qualquer resolução.

## Briefs para reproduzir a direção visual

- **ambient.png**: fundo de produção para um console premium, sem texto,
  logotipos, ícones ou interface sobreposta. Azul quase preto e grafite,
  com uma grande fita arquitetônica curva de metal prateado e reflexos
  lavanda no lado direito. Muito espaço negativo escuro à esquerda para
  a interface. Iluminação contida, elegante; sem ruído visual.
- **symbols.png**: atlas de oito símbolos tridimensionais em prata e vidro,
  organizados em quatro colunas e duas linhas, com espaçamento generoso,
  fundo escuro uniforme e nenhum texto. Ordem: biblioteca de jogos,
  nuvem com raio, bandeja de download, alto-falante; troféu, engrenagem,
  perfil, reproduzir. Mesmos materiais e iluminação do fundo.

O atlas original tem fundo escuro, não transparência. O shader suaviza as
extremidades de cada célula ao compor a arte sobre o dashboard.
As imagens oficiais das conquistas vêm dos serviços das lojas, não desta arte.

## Preparação e distribuição

`vitrine.exe --prepare-console-art assets/console` decodifica os PNGs com WIC
e gera os blocos BC7. Essa etapa ocorre durante a preparação dos assets,
nunca no laço de navegação.

| Recurso | Resolução BC7 | Bytes dos blocos |
|---|---:|---:|
| Fundo | 1536 × 864 | 1.327.104 |
| Símbolos | 1536 × 1024 | 1.572.864 |
| Marca | 128 × 128 | 16.384 |

`build.rs` copia as pastas `ambient`, `symbols` e `brand` para `assets/console` ao lado
do executável. As três ficam residentes antes do primeiro quadro, por
DirectStorage quando disponível e pela cópia DX12 convencional caso contrário.
As texturas reservam uma fatia cada; não usam a reserva mínima do catálogo.
Os 2.916.352 bytes acima não incluem alinhamento da GPU nem buffers de upload.

## Marca e ícone do aplicativo

`brand.png` e `app.ico` são desenhados por código, sem imagem de terceiros:
`fonte-icone/icone_matrix.py`. É um M aceso numa grade de cinco por cinco células: treze
acesas (do quase branco no alto ao verde fundo no pé) e doze apagadas, sobre uma placa
preta esverdeada. Nos tamanhos 16, 24 e 32 do `.ico` as hastes são cheias e as células
apagadas saem, para ler na barra de tarefas. A grade mora em `fonte-icone/marca.py`; é a
mesma de `src/matrix.rs`, que a desenha dentro do app, e da intro (`src/matrix_intro.rs`).
As três camadas `boot-*.png` são a marca gravada na esfera da abertura do tema Xbox.

```
python assets/console/fonte-icone/icone_matrix.py <pasta>        (copiar brand.png e app.ico)
python assets/console/fonte-icone/abertura_camadas.py <pasta>    (copiar boot-*.png)
vitrine.exe --prepare-console-art assets/console
```

Os títulos do tema Matrix usam a Chakra Petch (OFL 1.1, `fontes/CHAKRAPETCH-OFL.txt`),
reduzida e renomeada por `fontes/montar_titulo.py`.

## Pictogramas da interface

Os ícones dos menus vêm de `icones/tungsten-icons.ttf`, montada por
`fonte-icone/icones_fonte.py` com desenhos do Phosphor Icons (MIT; a licença
está em `icones/PHOSPHOR-LICENSE.txt` e vai junto do aplicativo). A fonte fica
dentro do executável e é registrada só no processo. Cada glifo ocupa o código
que o Segoe Fluent Icons usava: sem a fonte, o Segoe do Windows desenha no lugar.

`app.rc` incorpora o recurso 101 ao executável; a classe da janela também usa
esse recurso. O cabeçalho usa a versão BC7 residente, sem decodificar o PNG ao
abrir. Os pictogramas da Home, do menu rápido e do cabeçalho da biblioteca
passaram a ser os mesmos Segoe Fluent Icons das configurações; a arte 3D de
`symbols.png` continua no repositório, mas não é mais usada nos chips.

Prompt da marca anterior (substituída), mantido como registro:

> Create a finished square Windows application icon for Vitrine, a premium native PC gaming console dashboard. One centered distinctive abstract emblem: two interlocking architectural portals / folded metallic ribbons forming a dimensional open doorway, suggesting a luminous display window and a forward path. NOT a letter V, no letters, no words, no generic controller, no Xbox or PlayStation branding. Bold simple silhouette that reads at 24 pixels. Polished satin titanium and frosted pale lavender glass, restrained violet rim light, crisp geometric bevels. Background is perfectly uniform very dark midnight navy #0b0f18 filling the entire square edge to edge. Emblem fills about 76% of width and height with generous even safe margins; frontal view with very slight dimensional depth, visually centered, no external shadow outside the square, no rounded outer app tile, no checkerboard. Tasteful industrial hardware identity with high contrast and elegant negative space. Single icon only, no mockup, no presentation sheet, no surrounding interface. 1024x1024.
