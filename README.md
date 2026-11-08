# Vitrine

Um menu de console para PC, pensado para sofá, televisão e controle como
interface principal. O roadmap inclui os recursos de sistema ainda pendentes.

A biblioteca é inspirada no [Omakade](https://github.com/btsouth/omakade) — grade de
capas, cabeçalho com abas e busca, cartão com pílula de estado e barra de
progresso. Os jogos instalados vêm do disco, a conta e as conquistas vêm do
Xbox, e o catálogo vem de fontes no formato do Hydra. Entre o estado e o pixel
não há navegador, motor de jogo nem camada de interface de propósito geral:
Win32 e DirectX 12, uma chamada de desenho por quadro.

## Home e menu rápido

A abertura normal entra na Home. PS/Xbox abre o menu rápido com o jogo atual,
retomar, Home, volume, mudo, configurações, fechar jogo e energia. Desligar,
reiniciar e fechar pedem confirmação. Configurações → Som também abre o volume.
Detalhes e limites: [menu do console](docs/CONSOLE-MENU.md).

## Movimento e vidro

As telas de sistema usam estrutura de console com acabamento de vidro líquido:
lâminas translúcidas sobre luz colorida, foco como uma lente que desliza.
O movimento nunca atrasa a entrada — o estado muda no quadro do toque, o primeiro
quadro já é o maior passo, e tudo encaixa exatamente e devolve o laço ao repouso.
Sem passo de desfoque: dois modos novos no mesmo shader, a mesma chamada de
desenho. Respeita "Mostrar animações" do Windows.
Detalhes e medidas: [movimento e vidro](docs/MOTION-GLASS.md).

Biblioteca, Catálogo e Downloads usam a mesma moldura da Home: barra de abas
com lente, destaque do jogo em foco, grade de capas com anel que anda de capa
em capa e entrada em cascata. Em 4K, o processo caiu de 260 MB para 133 MB
residentes. Detalhes: [Biblioteca de console](docs/BIBLIOTECA-CONSOLE.md).

## Do download ao jogo

`.zip`, `.7z` e `.rar` descompactam sozinhos com o
[HatchZip](https://github.com/xevrion/hatchzip), que corta o arquivo enquanto
extrai: só precisa do espaço do jogo. Repacks com autoinstalador (FitGirl, DODI)
viram um cartão "Instalar": a instalação é silenciosa, cada `.bin` já lido é
apagado no caminho e o jogo entra na biblioteca. Se o instalador falhar depois de
partes apagadas, o repack precisa ser baixado de novo.
Detalhes e limites: [HatchZip e repacks](docs/HATCHZIP-E-REPACKS.md).

## Números

A validação atual, sem PGO, está em [Home e menu rápido](docs/CONSOLE-MENU.md):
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
validação da versão 1.5.0 sem PGO está em [docs/ASSISTENTE.md](docs/ASSISTENTE.md). A tabela inteira, incluindo
tudo o que foi testado e perdeu, está em [docs/PLANO.md](docs/PLANO.md).

## Compilar e rodar

```
cargo build --release --bins
target\release\vitrine_shell.exe
```

As duas DLLs do DirectStorage precisam ficar ao lado do executável — o build as
copia sozinho. Sem elas o programa abre igual e a leitura das capas fica quase
três vezes mais lenta.

### Terminal

Com a Vitrine aberta, `vitrine_cli.exe` envia downloads para a mesma fila e
consulta o progresso em JSON:

```powershell
.\vitrine_cli.exe download 'https://servidor/jogo.zip' --title 'Meu jogo'
.\vitrine_cli.exe download --source 'https://servidor/fonte.json' --match 'Título e versão'
.\vitrine_cli.exe queue
```

`--match` precisa encontrar exatamente uma entrada utilizável da fonte; em caso
de ambiguidade, o comando mostra os títulos encontrados. Magnets também são
aceitos. Repetir um endereço usa a identidade da tarefa existente. A confirmação
inclui o ID e a pasta, depois de a Vitrine gravar a tarefa no disco. Se estiver
fechada ou numa versão anterior sem CLI, o pedido fica salvo e o comando informa
a falta de confirmação. Ele será processado ao abrir a versão atualizada.

Para instalar, execute **`Vitrine-1.9.8-Setup.exe`**. Ele instala em
`C:\Program Files\Vitrine`, cria os atalhos e registra a Vitrine e o
desinstalador no Windows. Inclui as DLLs, o auxiliar Steam, as artes e o
runtime Visual C++ quando necessário. A versão instalada abre sem terminal.
Atualização e remoção preservam os dados em `%LOCALAPPDATA%\Vitrine` e os jogos.
Detalhes: [instalação](docs/INSTALACAO.md) e [guia](docs/GUIA.html).

O build comum usa as otimizações de release; `scripts/pgo.sh` adiciona PGO.

A janela usa a resolução ativa do monitor, incluindo 3840×2160 nativo. As
resoluções de `--ui-size` são apenas para capturas e testes de diagnóstico.

## Recuperação

O atalho inicia `vitrine_shell.exe`, um supervisor separado. Se o painel falha,
existem duas novas tentativas antes de uma recuperação por controle, independente
do DX12. Ela oferece reinício, gráficos de compatibilidade e diagnóstico local.
Não encerra jogos quando o painel falha. O menu Iniciar também tem **Recuperação da Vitrine**.
Detalhes e limites: [recuperação](docs/RECUPERACAO.md).

## O controle

A navegação da Vitrine é feita pelo controle. A compatibilidade de launchers
externos depende do assistente e do aplicativo.

    A          abre o jogo / confirma
    B          volta
    X          favorita  (nas configuracoes: atualizar as fontes)
    Y          abre a busca, com teclado na tela
    LB / RB    troca de fonte  (nas configuracoes: liga e desliga o som)
    LT / RT    troca de filtro: tudo, favoritos, recentes
    MENU       abre as configuracoes
    PS / Xbox  menu rápido; novamente retoma o jogo ativo

Nas configuracoes: cima/baixo troca de secao, esquerda/direita escolhe a acao.
Na fila de downloads: A pausa e retoma, X cancela, LB/RB troca a pasta.

**Ajustes → Controle** permite seleção automática, Xbox ou PlayStation. Os
atalhos usam os PNGs coloridos originais do Steam Input distribuídos pela Valve.
Origem, mapeamento e preparação: [ícones dos controles](docs/CONTROLLER-GLYPHS.md).

No teclado da tela: `A` digita, `X` apaga, `Y` alterna maiúscula, `LB` é
espaço, `MENU` confirma e `B` cancela.

Quem estiver de teclado continua tendo `F2` busca, `F5` Xbox, `F8` abre a lista
de fontes e `Esc` sai.

Para conferir sem tomar a tela:

```
target\release\vitrine.exe --frames 400 --shot tela.bmp
```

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
fontes tem sua própria aba. Epic e GOG ainda não têm descoberta automática.

## Xbox

`F5` procura o token de sessão na memória do aplicativo Xbox aberto, valida
contra o serviço, e então lê o perfil, a lista de títulos, o tempo jogado e a
contagem de conquistas de cada um. O aplicativo oficial precisa estar aberto e
com a conta ativa.

A lógica Xbox inteira vem do `xau-core`, embarcado em `vendor/xau-rs`.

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
[docs/PLANO.md](docs/PLANO.md).

## Como o controle e lido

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


### Launchers pelo controle (1.8.1)

Durante a abertura, a janela original do launcher aparece sobre um painel DX12.
O analógico move o mouse e A/cruz clica. Se nenhum jogo for identificado em 15 segundos,
a tentativa é encerrada e a Home retorna. Shadow of the Tomb Raider tem identificação
separada para launcher, opções e jogo, mesmo quando usam o mesmo processo.
O assistente manual mantém UI Automation isolada e teclado na tela.
[Uso e limites](docs/ASSISTENTE.md) · [Roteiro HYPER CONSOLE](docs/HYPER-CONSOLE.md).

Sistema, sessão, captura e configurações nativas: [SISTEMA-CONSOLE.md](docs/SISTEMA-CONSOLE.md).
Atualização do painel e reversão de versão: [ATUALIZACOES.md](docs/ATUALIZACOES.md).

## Downloads e Clássicos (1.8.2)

Torrent interno, Real-Debrid com chave protegida pelo Windows e configuração de emuladores pelo controle. Veja [Downloads e Clássicos](docs/DOWNLOADS-CLASSICOS.md) para uso, formatos, fontes verificadas e limites reais dos testes.
