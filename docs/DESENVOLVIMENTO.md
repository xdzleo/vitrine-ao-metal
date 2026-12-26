# Desenvolvimento do Matrix

O que interessa a quem compila, mede ou mexe no código. O nome interno continua Vitrine:
executáveis, pasta de dados e variáveis.

## Compilar e rodar

```
cargo build --release --bins
target\release\vitrine_shell.exe
```

As duas DLLs do DirectStorage precisam ficar ao lado do executável — o build as
copia sozinho. Sem elas o programa abre igual e a leitura das capas fica quase
três vezes mais lenta.

Para conferir sem tomar a tela:

```
target\release\vitrine.exe --frames 400 --shot tela.bmp
```

O pacote final sai de `scripts/pgo.sh`, `scripts/build-installer.py` e `scripts/build-dashboard-package.py`:
ver [atualizações](ATUALIZACOES.md). O build comum usa as otimizações de release; o `pgo.sh` adiciona PGO.
A janela usa a resolução ativa do monitor, incluindo 3840×2160. As resoluções de `--ui-size` são só para
capturas e testes.

## Terminal

Com o Matrix aberto, `vitrine_cli.exe` envia downloads para a mesma fila e
consulta o progresso em JSON:

```powershell
.\vitrine_cli.exe download 'https://servidor/jogo.zip' --title 'Meu jogo'
.\vitrine_cli.exe download --source 'https://servidor/fonte.json' --match 'Título e versão'
.\vitrine_cli.exe queue
```

`--match` precisa encontrar exatamente uma entrada utilizável da fonte; em caso
de ambiguidade, o comando mostra os títulos encontrados. Magnets também são
aceitos. Repetir um endereço usa a identidade da tarefa existente. A confirmação
inclui o ID e a pasta, depois de o Matrix gravar a tarefa no disco. Se estiver
fechado ou numa versão anterior sem CLI, o pedido fica salvo e o comando informa
a falta de confirmação. Ele será processado ao abrir a versão atualizada.

## Números

A validação atual, sem PGO, está em [Home e menu rápido](CONSOLE-MENU.md):
5.000 entradas sintéticas, 0,172 ms de mediana de processamento por quadro;
repouso da Home em 0,47% de um núcleo. São medidas desta máquina, não garantias
para outros PCs nem latência física de entrada até o display.

Registros históricos abaixo, medidos, não estimados — RTX 5090, Ryzen 9800X3D, 2560x1440, 359 Hz:

    CPU por quadro              mediana 0.129 ms
    chamadas de desenho/quadro  1
    montagem da tela            33.6 us para 1619 retangulos (20.7 ns cada)
    peso em repouso             0.16% a 0.31% de um nucleo
    memoria do quadro           1.3 MB de 8 MB na arena pre-alocada
    varredura dos instalados    2.6 ms para 51 jogos
    1009 capas residentes       97 ms por DirectStorage, 271 ms pela via comum

O custo por quadro depende do tamanho da janela, não do tamanho da biblioteca.

Os builds usados nas medições acima usam PGO, que valeu 20% nessa carga, e AVX2 —
`target-cpu=native` foi **medido e saiu pior**. As medições são históricas; a
validação da versão 1.5.0 sem PGO está em [docs/ASSISTENTE.md](ASSISTENTE.md). A tabela inteira, incluindo
tudo o que foi testado e perdeu, está em [docs/PLANO.md](PLANO.md).

## Visual e movimento

Preto esverdeado, e a luz verde só onde a pessoa está: o foco muda o preenchimento
inteiro, para se ler do sofá. Cor, letra e forma: [DESIGN.md](../DESIGN.md).
O movimento nunca atrasa a entrada — o estado muda no quadro do toque, o primeiro
quadro já é o maior passo, e tudo encaixa exatamente e devolve o laço ao repouso.
Uma chamada de desenho por quadro, sem passo de desfoque. Respeita "Mostrar
animações" do Windows. Detalhes e medidas: [movimento](MOTION-GLASS.md).

Biblioteca, Catálogo e Downloads usam a mesma moldura da Home: barra de abas
com lente, destaque do jogo em foco, grade de capas com anel que anda de capa
em capa e entrada em cascata. Em 4K, o processo caiu de 260 MB para 133 MB
residentes. Detalhes: [Biblioteca de console](BIBLIOTECA-CONSOLE.md).

## Os jogos instalados

A grade abre com o que está no disco. `libraryfolders.vdf` diz onde ficam as
bibliotecas da Steam — inclusive as de outros discos — e cada `appmanifest`
descreve um jogo. Ler o arquivo em vez de perguntar à Steam faz isso funcionar
com ela fechada, que é o caso de um menu que abre antes de tudo.

A varredura acontece **antes do primeiro quadro**, de propósito: 2,6 ms cabem
na abertura, e pagar ali é o que faz a grade nascer certa em vez de trocar de
conteúdo na frente da pessoa.

Títulos Xbox conhecidos pela integração também entram quando seu pacote está
registrado para o usuário Windows, a pasta existe e há um alvo de abertura.
O histórico da conta sozinho não adiciona jogos à biblioteca. O catálogo de
fontes tem sua própria aba. Os da Epic, da GOG e das outras lojas
vêm de `src/lojas_pc.rs`, lidos do disco e do registro.

## Xbox

`F5` procura o token de sessão na memória do aplicativo Xbox aberto, valida
contra o serviço, e então lê o perfil, a lista de títulos, o tempo jogado e a
contagem de conquistas de cada um. O aplicativo oficial precisa estar aberto e
com a conta ativa.

A lógica Xbox inteira vem do `xau-core`, embarcado em `vendor/xau-rs`.

## Como o controle é lido

`vitrine.exe --input-probe 10` mede a taxa real do teu controle: mexa no
analógico durante a sondagem e ele imprime o intervalo entre relatórios.

Dois caminhos, escolhidos sozinho:

- **HID direto** para DualSense, Switch Pro e os controles de 2,4 GHz que
  entregam mil leituras por segundo. `ReadFile` sobreposto acorda a thread na
  própria interrupção do USB, sem intervalo de consulta nosso somando atraso.
- **XInput** para os controles de Xbox, que no Windows não são HID comuns e só
  o `xusb` enxerga. Sem chamada que bloqueia, então a consulta é feita por um
  temporizador de alta resolução, não por `Sleep`.

Um controle de Xbox aparece duas vezes na lista de HID: a segunda é a
"XINPUT compatible HID device", que abre sem erro e nunca entrega relatório
nenhum. O `IG_` no caminho do dispositivo é o que separa as duas.

## Estrutura

src/main.rs      janela, DirectX 12, laco de quadro
    src/layout.rs    onde cada coisa fica na tela
    src/theme.rs     paleta e medidas
    src/library.rs   a biblioteca em arrays paralelos
    src/text.rs      atlas de glifos
    src/arena.rs     memoria do quadro
    src/input.rs     thread de entrada e fila sem travas
    src/xbox.rs      ponte com a conta do Xbox
    src/installed.rs jogos ja instalados no disco (Steam)
    src/launch.rs    abrir um jogo e saber quando ele fechou
    src/covers.rs    baixar, redimensionar e comprimir capas
    src/cover_array.rs  a arte na memoria de video
    src/dstorage.rs  DirectStorage escrito a mao
    src/sound.rs     o som da navegacao, sintetizado
    src/settings.rs  preferencias que sobrevivem ao fechar

O plano de execução e as decisões de arquitetura estão em
[docs/PLANO.md](PLANO.md).
