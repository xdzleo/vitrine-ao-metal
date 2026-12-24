# Biblioteca, Catálogo e Downloads com cara de console

Até a 1.9.2, quem saía da Home para a Biblioteca ou o Catálogo caía na tela
antiga, herdada do Omakade: chips soltos, grade de cartões com texto embaixo e
cabeçalho em três fileiras. A Home já era console; o resto não. Agora as três
telas usam a mesma moldura da Home (`src/library_screen.rs`).

## A moldura

- 1760 de largura em 1920×1080, centrada e escalada pela menor proporção —
  a mesma composição em 720p, 1080p, 1440p, 4K e ultrawide.
- No alto: marca, **Downloads** (com contador), **Ajustes** e a cápsula da
  conta com foto, gamertag, pontuação e relógio — a mesma da Home.
- Abaixo: a barra de abas de vidro (Biblioteca, Steam, Xbox, Catálogo,
  Clássicos) com ícone, rótulo e a lente que desliza. A cor da aba tinge a luz
  do fundo e atravessa de uma para a outra ao trocar.
- O destaque: o nome do jogo em foco, grande, com origem, horas, conquistas e
  favorito. Fora da grade, o nome da aba, a contagem e o estado das fontes.
- À direita do destaque: Todos / Favoritos / Recentes num trilho só, com lente
  própria, e a busca.
- A grade: capas 2:3 sem texto embaixo, oito colunas, duas linhas inteiras
  visíveis em 16:9. A capa em foco cresce 6% e ganha o anel.
- No pé, a barra de legendas da Home.

## Movimento

Mesma regra de [movimento e vidro](MOTION-GLASS.md): o estado muda no quadro do
toque e o movimento só decide por onde os pixels passam.

| Canal | O que faz |
|---|---|
| `tab_lens`, `tab_on` | lente da barra de abas e quanto ela está acesa |
| `tab_color` | a cor da aba e a luz do fundo atravessam ao trocar |
| `mode_lens`, `mode_on` | lente dos filtros |
| `grid_col`, `grid_row` | o anel de foco anda de capa em capa, em diagonal quando precisa |
| `grid_on` | o anel some quando o foco sai da grade e volta quando entra |
| `grid_in` | cascata: ao chegar ou trocar de aba/filtro, as capas entram uma após a outra, vindas do lado para onde a aba andou |
| `dl_row` | a lente da fila de downloads |

Digitar na busca não dispara a cascata (cada letra seria uma onda). A primeira
tela da sessão não anima. Com "Mostrar animações" desligado no Windows, tudo
desenha o estado final.

## Navegação

    barra do alto   Downloads · Ajustes · Conta
          ↕
    abas            Biblioteca · Steam · Xbox · Catálogo · Clássicos
          ↕
    filtros         Todos · Favoritos · Recentes · Busca
          ↕
    grade

Esquerda e direita andam dentro da fileira; antes, atravessavam da busca para
Downloads e o foco pulava para o outro canto da tela.

## Custo

Nada aloca por capa: números vão para um buffer na pilha, títulos longos são
cortados sobre o próprio `&str`, a quebra de linha da capa provisória guarda os
cortes num vetor fixo. Antes, cada cartão visível fazia `format!` do subtítulo
e copiava o título a cada quadro.

Cada letra desenhada passava por um `HashMap`; Latin-1 agora é uma tabela
direta por fonte (`text::Font::latin`).

## Memória: de 260 MB para 133 MB

Medido em 31/10/2026, 3840×2160, RTX 5090, 1.000 capas no cache, biblioteca
de exemplo com 547 jogos, `--idle 8`, mesma máquina e mesmo perfil:

| | 1.9.2 | agora |
|---|---:|---:|
| residente (working set) | 260 MB | 133 MB |
| capas residentes na abertura | 81–86 ms | 83–86 ms |
| CPU por quadro, rolando a grade | mediana 0,125 ms | mediana 0,099 ms |
| repouso | 0,4–1,2% de um núcleo | 0,8–1,8% de um núcleo (mesma faixa, ruído) |

De onde veio:

- **DirectStorage sem descompressão.** O cache de capas é gravado cru (o
  GDeflate foi medido e descartado), mas o DirectStorage ligava a
  descompressão pela placa assim mesmo: ~95 MB residentes a sessão inteira.
  Agora, com o cache cru, as descompressões ficam desligadas
  (`Decompression::None`); com `.bc7g` (`--recomprimir`) volta a placa.
  `--dstorage-gpu-decomp` e `--dstorage-cpu-decomp` forçam cada uma.
- **O DirectStorage é solto depois da abertura**: ele só carrega o que já
  estava em disco; o resto sobe pelo envio por quadro.
- **As cópias do atlas de fontes saem da RAM** depois de subir para a placa:
  a região de envio (16 MB, que nem `drop` liberava, presa por uma referência
  em `ManuallyDrop`) e a cobertura na CPU (16 MB).

`VITRINE_MEM=1` imprime a memória privada e residente em cada etapa da
abertura, para achar o próximo vilão sem ferramenta externa.

## Fontes e downloads conferidos ao vivo (31/10/2026)

- `hydralinks.cloud`: 403 (verificação do Cloudflare) para as 7 fontes
  testadas, como já descrito em [fontes do Hydra](FONTES-HYDRA.md).
- Espelhos públicos no GitHub, pelo parser de produção: FitGirl 5.873,
  DODI 2.637, Xatab 7.321, OnlineFix 1.610, KaOsKrew 2.897, GOG 6.231,
  SteamRIP 785 de 786 (uma entrada com `hhttps://` é recusada, corretamente).
- Catálogo real na tela: FitGirl + SteamRIP agrupados por jogo, 896 capas da
  Steam baixadas, menu de download com as versões de cada fonte.
- Fila: link direto ✓, `.torrent` ✓, magnet do Debian ✓ (metadados em 3,8 s,
  58 MB em 8 s). O magnet do livro de teste do archive.org não obteve
  metadados em 10 min: esse enxame só tem semente HTTP dentro do `.torrent`,
  e o magnet não a carrega.
