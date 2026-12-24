# Console: implementação e evidências — 1.8.2

Trabalho individual em 09/09/2026. Nenhum agente adicional. Testes exclusivamente ocultos, sem controle físico, jogos reais ou troca do desktop do usuário. Base publicada: 1.8.1, commit b1a3e2a. Releases anteriores preservados.

## Implementado e verificado no escopo de teste

- [x] Retomar resolve a janela principal e confirma a ativação na thread da UI antes de ceder a tela; tentativas possuem prazo e identidade HWND/PID/criação.
- [x] Dashboard residente atrás do jogo, proteção de minimizar/fechar acidental e B repetido; saída explícita nas configurações com confirmação.
- [x] Instrumentação Guide: decisão, confirmação de foco quando disponível e submissão DX12. Teste oculto em 4K, sem afirmar input-to-photon.
- [x] Encerramento sinalizado do processo, sem aguardar o debounce de três segundos quando os processos de jogo realmente morreram.
- [x] Avisos próprios expiram em 15 segundos. Fechamento solicitado para diálogos reconhecidos do jogo; não afeta aplicativos alheios, UAC ou um novo assistente aberto depois daquele erro.
- [x] Real-Debrid: API key por controle, /user, OAuth, hoster, PUT de metadados .torrent, proteção DPAPI e interrupção após 401.
- [x] Torrent interno com aria2 oficial isolado: fila, progresso, pausa, retomada, SHA256, arquivos de controle persistentes e sem terminal.
- [x] Sete fontes testadas ao vivo e pelo leitor Rust real. Não foram baixados jogos comerciais.
- [x] Emuladores e Clássicos: perfis equivalentes aos usados na referência Hydra local, navegador por controle, cadastro/remoção de pastas, scanner de arquivos instalados e execução rastreada.
- [x] Suíte: 227 testes do aplicativo, 5 do helper e 29 do supervisor — 261 aprovados. Cinco integrações ficam ignoradas por padrão no aplicativo (uma delas também compila no supervisor). Torrent, emuladores, fontes e pacote de atualização são executadas separadamente; a integração antiga que abre janelas não é rodada neste trabalho.
- [x] Renderização oculta: Home, biblioteca, configurações, 5.000 entradas e navegador de Clássicos em 3840×2160; teclados de chave/API e fontes, confirmação de saída e B repetido exercitados.
- [x] Instalador: instalação, atualização, execução oculta, motor de torrent e desinstalação aprovados sob identidade separada em Program Files. Pacote final e publicação: consultar VALIDATION.json da release.

## Evidências reproduzíveis

- `scripts/torrent-local-smoke.py`: peers locais reais, magnet e URL .torrent, payload sintético de 2 MiB, pausa/retomada imediata. SHA256: `91d3beb88a9b2f778a6c44a1c53b63d3c79931845a9aef84b3fb414610bd1938`. Resultado `artifacts/torrent-smoke/1788941786864306900`.
- `debrid::tests::local_protocol_auth_hoster_torrent_and_stop_on_401`: servidor HTTP local verifica métodos, formulário, corpo binário, ausência da credencial no host dos metadados e silêncio depois do 401. Corrigido no próprio teste o socket aceito que herdava modo não bloqueante no Windows.
- `scripts/emulator-background-smoke.py`: cinco executáveis sintéticos ocultos, argumentos preservados, término confirmado e recusa de arquivo fora das pastas. `artifacts/emulator-smoke/1788941189938775200`.
- `scripts/classics-controller-smoke.py`: seleção do executável/pasta, importação e remoção sem apagar jogo, teclados de chave/fontes e confirmação de saída. `artifacts/classics-controller/1788941663487299900`. Imagens exportadas foram inspecionadas.
- `scripts/audit-sources.py` + `sources::audited_public_sources_use_the_production_parser`: FitGirl 5.873, DODI 2.637, Xatab 7.321, OnlineFix 1.610, KaosKrew 2.897, GOG 6.231, SteamRip 785 entradas utilizáveis. Uma entrada inválida do SteamRip ignorada. `artifacts/source-audit/result.json`.
- `scripts/guide-background-bench.py`: 30 amostras após aquecimento por versão; `artifacts/guide-bench/1788941917723514500`.
- `scripts/background-smoke.py`: `artifacts/background-test/1788941919306602400`.
- `scripts/idle-smoke.py`: `artifacts/idle-smoke/1788941978613289000`. Home aquecida: 0,39% de um núcleo em 8 s, quatro quadros. Biblioteca supervisionada: quatro quadros, oito pulsos, maior intervalo 1.016 ms; CPU abaixo da resolução do contador nessa amostra, não CPU fisicamente zero.

| Medição oculta | 1.8.1 | 1.8.2 |
|---|---:|---:|
| Guide até estado observado, mediana | 1,737 ms | 1,608 ms |
| Guide até estado observado, p95 | 2,141 ms | 2,090 ms |
| Comando recebido até submissão GPU, mediana | Sem instrumentação equivalente | 0,094 ms |
| Comando recebido até submissão GPU, p95 | Sem instrumentação equivalente | 0,106 ms |

O tempo até estado observado inclui IPC e leitura do arquivo de diagnóstico. O processamento interno não inclui USB, Bluetooth, Present, varredura ou resposta dos pixels. O teste do callback de término mediu 0,282 ms de mediana/0,416 ms máximo em oito processos ocultos; não é o tempo até o monitor.

## Validação externa pendente

- [ ] A chave Real-Debrid existente respondeu HTTP 401 em consulta somente leitura. Não houve nova tentativa com a mesma chave. Download Premium real aguarda chave autorizada nas configurações.
- [ ] PS/Xbox físico → dashboard e Retomar com jogo real/monitor: não executados, conforme instrução de manter todos os testes ocultos. A bancada confirma os componentes e a renderização, não esse trajeto físico completo.

O Windows mantém UAC, tela de segurança e janelas de privilégios superiores. A Vitrine usa APIs documentadas; não injeta código, muda afinidade USB, remove políticas do sistema ou encerra processos alheios.

DirectStorage/DX12/BC7 permanecem no caminho nativo existente. O scanner de ROMs não busca automaticamente capas específicas das plataformas nem instala BIOS/firmware. Consulte DOWNLOADS-CLASSICOS.md.

O runtime de torrent fica em `media/aria2c.exe`, prefixo já permitido pelo atualizador e supervisor 1.8.0. O ZIP completo é conferido pelo próprio stage/verificador, sem ativar uma versão no perfil real.

## Publicação e próxima continuação

1.8.2 publicada no repositório privado: https://github.com/xdzleo/vitrine-ao-metal/releases/tag/v1.8.2 . Tag aponta para d9a2ab03ca9068bea9c8841560ef94370ef2c7f3; commits 430378d e d9a2ab0 enviados. Setup, Dashboard, checksums e VALIDATION.json tiveram SHA256 confirmado pelo GitHub. Não sobrescrever essa release.

- [x] Capas reais de Clássicos: concluído na 1.8.4, conforme evidências ao fim deste documento. XboxUnity por Title ID, arte PS3 local e sidecars nas cinco plataformas. Sem importar histórico da conta ou remasterizações por semelhança de nome.

Continuar esse trabalho sozinho pelo heartbeat já existente. Não repetir benchmarks aprovados sem mudança relevante. Não repetir chamadas com a chave RD recusada; aguardar credencial alterada nas configurações. Não executar testes físicos enquanto continua valendo a instrução de não mostrar janelas. Quando só restarem validações dependentes do usuário, pausar a continuação e informar claramente, evitando consumo de limite sem trabalho útil.


## Configurações redesenhadas — 1.8.3

- [x] Nove categorias, ícones nativos consistentes, foco em duas colunas,
  alternadores, opções exclusivas e teclado de configuração com a mesma paleta.
- [x] Submenus de sistema e Clássicos com o mesmo desenho. Imagens coloridas
  originais dos botões Xbox/PlayStation preservadas.
- [x] 265 testes Rust aprovados; navegação, teclados, preferências, submenus e
  100 pressionamentos de B testados ocultos em 4K e 1080p.
- [x] Textos longos e ícones reais do atlas validados também em 720p.
- [x] 90.000 amostras de montagem de tela em 4K: medianas entre 13,7 e 15,7 µs;
  p95 entre 14,7 e 16,7 µs. Apenas CPU de layout, não entrada física/GPU/monitor.

Evidências: `artifacts/settings-console/1788945265824711000-18588` (4K),
`artifacts/settings-console/1788945265824711000-27160` (1080p),
`artifacts/classics-controller/1788945017381576600`,
`artifacts/settings-all-tests.log`, `artifacts/settings-benchmark.jsonl`.
A bancada agora confirma a sequência do comando consumido; um quadro gerado por
relógio/worker não é mais confundido com entrega de entrada. A captura lê o último
estado completo enquanto o arquivo de diagnóstico é atualizado.

O novo pedido de visual foi concluído nesta continuação. A próxima pendência
independente continua sendo resolver capas reais de Clássicos, descrita acima.
Chave RD recusada e teste físico permanecem dependências externas; não repetir.


1.8.3 publicada e conferida no repositório privado:
https://github.com/xdzleo/vitrine-ao-metal/releases/tag/v1.8.3 .
Tag/commit: `4c8194a36e4f400fa448d67ee857adaa89095805`.
Setup e pacote Dashboard tiveram SHA256 confirmado pelo GitHub, junto dos
checksums e VALIDATION.json. Instalador: 54 arquivos verificados, Registro,
Program Files, atalhos, atualização e desinstalação preservando dados; renderer
instalado oculto em 4K. ZIP validado pelo atualizador sem ativar a versão no
perfil real. Evidências em `artifacts/releases/1.8.3/publication.json`,
`artifacts/installer-smoke-1.8.3.log`, `artifacts/update-package-1.8.3-test.log`.
Não sobrescrever essa release. A continuação existente permanece ativa para
as capas dos Clássicos; não repetir a validação de menus já aprovada.

## Clássicos: capas e filtro — 1.8.4

- [x] Identificação Xbox 360 por XEX, XDVDFS/ISO e cabeçalho GOD. Busca exata no
  XboxUnity, com prioridade para capa oficial; frente da caixa mantém o logotipo.
- [x] Arte PS3 local e imagens ao lado da ROM nas cinco plataformas. Proporção
  preservada e cache BC7 existente. Nenhuma decodificação no laço de desenho.
- [x] Importação e troca de arte sem reiniciar, preservando o URI de execução,
  favoritos e histórico. Nova abertura reutiliza a textura em cache.
- [x] Corrigido filtro de LB/RB: destaque e jogos exibidos mudam juntos. Abertura
  com `--tab` também filtra antes do primeiro quadro.
- [x] 275 testes Rust aprovados: 241 aplicativo, 5 helper, 29 supervisor.
  Evidência: `artifacts/classics-art-all-tests-final.log`.
- [x] Bancada final oculta 4K: `artifacts/classics-art/1788949051932312900-1232`.
  Cinco ROMs sintéticas, importação por controle, inclusão/troca de imagens,
  ficha real de Halo 3, voltar/rolar, filtro, reinício e cache intacto. Capturas
  `preview-2.png` e `preview-4.png` inspecionadas. Nenhum jogo/emulador iniciado.

A primeira consulta pública produziu a capa BC7 em
`artifacts/classics-art/1788948703123366300-30004/profile/Vitrine/capas/f80fb912d6b1816b.bc7`.
O fluxo de UI dessa tentativa revelou o filtro antigo e pressupostos incorretos
da bancada sobre B nas Configurações; não foi contado como teste integral aprovado.
Uma consulta posterior falhou; a bancada final usou `--unity-cache` para reutilizar
a capa real já obtida, sem novas requisições. Falha online tem intervalo de
15 minutos antes de tentar o mesmo título novamente.

Na segunda abertura oculta: 54 capas do cache carregadas por DirectStorage em
9 ms; descoberta de 55 entradas em 4,4 ms; primeiro quadro fora da tela em
308,4 ms. São amostras de diagnóstico, não comparação estatística de boot nem
latência física. Arte local de PS1/PS2/PS3/Switch na bancada é um padrão rotulado
de teste, não material distribuído como capa de jogo.

Limites de suporte: PS1/PS2/Switch precisam de arte local; não há busca online
por nome. PS3 usa o próprio ícone quando não há capa. Não instala BIOS/firmware.
Consulte CLASSICS-ART.md. Ao terminar a publicação 1.8.4, só restam as duas
validações externas já registradas: credencial RD válida e testes físicos de
controle/jogo. Pausar o heartbeat nesse ponto; não gastar limite repetindo
testes aprovados ou a chave recusada.

### Publicação concluída e continuação pausada

1.8.4 publicada em https://github.com/xdzleo/vitrine-ao-metal/releases/tag/v1.8.4 .
Tag/commit `c42516f6a41dde3ce0c91394026289cb7c26bc2c`, release privada 385418152.
Setup de 66.560.101 bytes e Dashboard de 66.324.719 bytes, checksums e
VALIDATION.json tiveram SHA256 confirmado pelo GitHub. Nenhuma release anterior
foi alterada. `artifacts/releases/1.8.4/publication.json` contém os resultados.

Instalador: 55 arquivos conferidos, Program Files/Registro/atalhos, atualização,
execução GUI oculta em 4K e desinstalação preservando dados. Evidência:
`artifacts/installer-smoke/1788949195284069000`. Pacote Dashboard conferido pelo
verificador real, supervisor mínimo 1.8.0, sem ativar versão no perfil real:
`artifacts/update-package-1.8.4-test.log`.

Heartbeat `concluir-corre-es-da-vitrine` pausado após a publicação em 09/09/2026.
Não criar outra continuação nem repetir verificações sem nova solicitação ou
mudança relevante. Continuam pendentes a chave RD autorizada e o teste físico
de Guide/Retomar com jogo/monitor. Não se afirma que essas validações passaram.

## Jogo real: menu durante o jogo, travamento e queda — 20/10/2026

Primeiro teste com um jogo comercial de verdade, a pedido do dono da máquina:
**Sekiro: Shadows Die Twice** (Steam 814380), aberto pela Vitrine pelo mesmo
caminho do "Jogar" (`steam://rungameid` + pasta de instalação), com a nova
bandeira `--session-test-steam <appid>`. Roteiro: `scripts/real-game-smoke.ps1`
(`-Mode hang` ou `-Mode crash`). Ele confere a cada 25 ms quem está em primeiro
plano; "área de trabalho" é Progman/WorkerW/Shell_TrayWnd/explorer ou nenhuma
janela.

| Cenário | Resultado |
|---|---|
| Jogo abre e vai para a frente | 3,1–4,1 s depois do "Jogar" |
| Dashboard atrás do jogo | não minimizada; é a janela logo abaixo do jogo na ordem Z |
| Guide durante o jogo → menu rápido | 71–101 ms (mensagem → janela em primeiro plano) |
| Guide de novo → mesmo jogo | 68–86 ms |
| Jogo travado (todas as threads suspensas, "Não respondendo") → Guide | 5 ms até o menu |
| "Fechar jogo" com o jogo travado | 3,8 s (WM_CLOSE ignorado, depois `TerminateProcess` pelo handle verificado) |
| Jogo cai (processo morto à força) | dashboard na frente 2,7 ms depois da morte; 1,9–3,2 ms sem janela dona |
| Win+D no meio do jogo | área de trabalho nunca em primeiro plano |
| Área de trabalho em primeiro plano em algum momento | **nunca**, nos quatro roteiros |

Corrigido a partir do teste:

- O quadro parado atrás do jogo era o último menu ("Seu jogo continua
  aberto"): escondida, a janela não desenha. Agora, ao devolver a tela ao jogo,
  a Home é pintada uma vez atrás dele, já no estado final (sem a entrada pela
  metade). É ela que aparece se o jogo cair.
- Queda: a sessão avisa o fim **antes** da varredura de processos.
- Jogo da Steam ganha 90 s para abrir (15 s para os outros). Com 15, um jogo
  que demora (shaders, nuvem, anti-cheat) perdia o dono no meio da abertura e
  depois era tratado como janela estranha.
- "Sekiro™: Shadows Die Twice" virava "Sekiro : Shadows…": a fonte não tem ™.

Não coberto: o botão Guide FÍSICO (o roteiro entra pelo mesmo tratador, por
mensagem), jogos em tela cheia exclusiva com anti-cheat, e jogos com launcher
próprio. A barra de tarefas e o Explorer continuam existindo; a conta dedicada
sem Explorer (CustomShell) segue em "Boot e recuperação" do HYPER-CONSOLE.md.

### Tela cheia exclusiva: Lies of P (teste do dono, controle DualSense)

No teste com o controle físico, Guide abriu o menu, mas "Retomar" disse que a
janela do jogo não estava disponível. Lida ao vivo, a janela do Lies of P
(Unreal 4, tela cheia exclusiva) estava com cliente 0×0, retângulo
(32767,0,32767,0) e "não respondendo": é como o jogo fica ao perder o foco. A
busca da janela descartava área zero. Corrigido:

- a janela do jogo vale mesmo com 0×0 (minimizada ou em tela cheia exclusiva);
- retângulo colapsado também é restaurado antes de ativar;
- o "Ghost" do DWM (a janela de "não respondendo") conta como o próprio jogo
  para o guarda de foco e para a confirmação de retomar
  (`HungWindowFromGhostWindow`, resolvido em tempo de execução);
- retomar espera 3 s (antes 0,8 s): a troca de modo de vídeo leva esse tempo;
- jogo travado ao retomar mostra "O jogo parou de responder…" em vez de erro
  genérico.

Reteste com `real-game-smoke.ps1 -AppId 1627720`: o jogo **caiu sozinho** ao
perder o foco — "Fatal error!", acesso a endereço nulo, com a MESMA pilha de
três quedas anteriores do próprio dono (01:30, 01:33 e 01:39 do mesmo dia,
antes destes testes). O ReShade.log mostra a queda em
`SetFullscreenState(FALSE)` seguida de "ReLimiter Degraded": o ReShade com o
complemento ReLimiter instalado no jogo não sobrevive à saída da tela cheia
(qualquer Alt+Tab faz isso). Mesmo assim: Retomar alcançou a janela do jogo, o
diálogo de erro apareceu no assistente pelo controle e a área de trabalho
nunca ficou em primeiro plano. Sekiro passou de novo pelos mesmos roteiros com
a correção.

Reteste nos dois modos, com a correção (`GameUserSettings.ini` trocado e depois
devolvido idêntico ao original; nenhum complemento do ReShade mexido):

| Lies of P | Guide → menu | Retomar | Fechar travado | Queda do jogo |
|---|---:|---:|---:|---|
| Tela cheia sem bordas | 90 ms | 98 ms | 3,8 s | não |
| Tela cheia exclusiva | 76 ms | 321 ms (troca de modo) | 4,0 s | não, desta vez |

A queda com ReLimiter é intermitente: na rodada exclusiva ele registrou
"STALL" na transição e o jogo sobreviveu. Ao retomar o Lies of P, há 33–45 ms
sem janela ativa enquanto a thread do jogo aceita o foco; a dashboard continua
desenhada durante esse tempo. Nos dois modos a área de trabalho não apareceu.

## Tela do console (Configurações → Tela) — 21/10/2026

Nova categoria **Tela** (a décima, no fim do trilho, para não deslocar os
índices usados por roteiros). Lista os monitores ligados com nome, resolução,
frequência e qual é a principal do Windows; um alternador **Jogos sempre nesta
tela** (ligado por padrão).

- **Escolher um monitor** grava o caminho dele (`monitorDevicePath` do
  DisplayConfig, estável entre reinícios; `\.\DISPLAYn` muda) e reinicia a
  Vitrine nele: o swap chain e o atlas são do tamanho da tela. Monitor
  desligado: a Vitrine abre na principal e volta quando ele voltar.
- **Jogos sempre nesta tela** torna o monitor a principal do Windows
  (`ChangeDisplaySettingsEx` com `CDS_SET_PRIMARY`, todo o arranjo deslocado
  junto): é onde jogos em tela cheia exclusiva abrem, e esses não podem ser
  movidos depois. Janelas de jogo — da sessão, ou de qualquer processo com
  executável numa pasta de jogos instalados (Steam, Xbox, pasta da Vitrine),
  inclusive aberto por fora — que aparecem em outra tela são levadas para a do
  console (sem borda cobrindo a tela: cobre a nova; comum: mesmo tamanho e
  posição relativa; `SWP_ASYNCWINDOWPOS`, jogo travado não trava a Vitrine).
- **A outra tela fica livre**: a guarda de foco só age na tela do console. Na
  área de trabalho, que cobre todas as telas, vale a tela sob o cursor.
- Jogo aberto por fora na tela do console não é mais "janela estranha": a
  guarda não puxa a Vitrine por cima dele.
- Resolução e frequência (Configurações do console → Tela) agora mudam o
  monitor do console, não sempre a principal; trocar o modo não mexe na
  posição dele no arranjo.
- Monitor ligado/desligado (`WM_DISPLAYCHANGE`): a janela volta para a tela do
  console; com outro tamanho a Vitrine reinicia — nunca no meio de um jogo.

Verificado nesta máquina com **um** monitor (Odyssey G60SD, 2560×1440, 360 Hz):
seção desenhada em 1080p, 298 testes (3 novos: listagem real, escolha ausente
cai na principal, cálculo do retângulo ao mover) e Sekiro de novo pelos
roteiros (Guide 96 ms, retomar 95 ms, queda 11,7 ms, área de trabalho nunca).
**Não verificado: duas telas ligadas** — trocar de monitor, tornar principal e
mover janela de jogo dependem da segunda tela conectada.

### Duas telas de verdade (Odyssey G60SD + TV Samsung S90F) — 22/10/2026

Com a TV ligada, a seção Tela foi usada pelo dono com o controle e conferida
por `--telas` (diagnóstico que só valida, `SDC_VALIDATE`) e por
`scripts/tv-popup-smoke.ps1` (capturas só da tela do console).

Corrigido a partir do uso real:

- **Tornar principal não fazia nada.** Movia tela por tela com
  `ChangeDisplaySettingsEx`, começando pela principal atual, e o Windows recusa
  tirá-la de (0, 0) (DISP_CHANGE_FAILED) — a operação parava antes da TV.
  Agora o arranjo inteiro vai numa chamada (`SetDisplayConfig`). Trocar
  TV ↔ monitor funcionou nos dois sentidos.
- **O erro sumia**: a seção Tela não mostrava a linha de estado. Mostra o
  resultado ("S90F agora é a tela principal do Windows") ou o erro.
- **Reiniciar na outra tela** precisa do `vitrine_shell.exe` ao lado (o
  instalador já leva; a cópia de teste só tinha o `vitrine.exe`).
- **O controle não vinha junto**: com o foco na outra tela, a Vitrine não lia
  o controle. Ela abre com o foco, e sem jogo aberto um botão do controle traz
  a Vitrine para a frente (o primeiro toque só acorda).
- **A Vitrine parava de desenhar** com o foco na outra tela, e a **barra de
  tarefas cobria a TV**. Ela desenha enquanto estiver à vista na tela dela e
  fica "sempre no topo" só enquanto é o conteúdo da tela (nunca sobre jogo).
- **A janela principal da Steam** (loja) vinha para a frente ao abrir um jogo e
  ficava por cima sem como fechar no controle: na tela do console ela é
  minimizada.
- **Tela cheia exclusiva não se move**: o Shadow of the Tomb Raider (exclusiva
  no monitor 0) caiu quando a janela foi levada para a TV. Janela que cobre a
  tela inteira não anda mais; com "Jogos sempre nesta tela", a Vitrine devolve
  a principal do Windows para a tela do console ao abrir (nunca nos testes).

### Nada prende a tela: janelas por cima, LB + RB fecha

Qualquer janela que aparece por cima na tela do console — caixa de erro, o
"Iniciando..." da Steam (trazido da outra tela durante a abertura), um
launcher — vem para o meio da Vitrine, como ela mesma, com o controle:
direcional = setas, analógico = cursor, A = Enter depois do direcional (clique
depois do cursor), B = Esc/voltar, e **"LB + RB  Fechar janela"** sempre à vista
no alto. LB+RB pede para a janela fechar; se ela ignorar, em 1,5 s sai da frente
minimizada, e a Vitrine volta ao menu (rápido, se há jogo aberto). LB ou RB
sozinho espera o par por 400 ms e, sem par, vale como toque normal. Diálogos de
processos de jogo que abrem na outra tela também são trazidos; as janelas da
pessoa na outra tela não. Usar a outra tela não desfaz a apresentação.

Shadow of the Tomb Raider (build 492): launcher e jogo usam a mesma classe de
janela (`TR11NxApp`); só o título do jogo tem "build". O perfil ganhou
`game_titles` — antes o jogo era tratado como launcher e fechado aos 90 s.

Conferido na TV (com o jogo apontado para ela pela própria configuração dele,
devolvida depois): caixa de teste no meio e fechada por LB+RB; "Iniciando..."
apresentado; launcher do Shadow of the Tomb Raider no meio, com o direcional
movendo de "Jogar" para "Opções" e de volta, A em "Jogar" e o jogo rodando na
TV em 4K. 298 testes.
