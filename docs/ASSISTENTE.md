# Aplicativos pelo controle

Em **Configurações → Aplicativos**, ative o assistente automático ou abra o último
aplicativo externo. O modo automático observa launchers conhecidos durante a sessão
que você abriu pela biblioteca. A janela original fica sobre um painel da Vitrine,
com o nome do jogo, instruções do controle e contagem regressiva. O analógico
esquerdo move o cursor; A/cruz ou RT/R2 clica. Opções e diálogos continuam sendo
os do próprio launcher. Ele não clica em Jogar ou em consentimentos sozinho.

Se o jogo não abrir em **15 segundos**, a Vitrine fecha o launcher daquela tentativa
e volta à Home. O encerramento começa no prazo e concede até 4 segundos para o
processo responder. Assim que aparece uma janela de jogo, o prazo é cancelado e
a tradução para mouse termina. A transição também é conferida durante o fechamento.

Shadow of the Tomb Raider usa o mesmo executável para launcher e jogo. O perfil
identifica suas classes de janela: TR11NxApp, o diálogo #32770 e a janela do jogo.
Um launcher ou diálogo de opções não registra tempo jogado.

A janela externa mantém processo, DPI e entrada próprios, posicionada sobre o painel.
Não há reparenting, captura por quadro, injeção de DLL nem transmissão de vídeo.
A escolha evita reinicializar o contexto de DPI do processo externo, comportamento
documentado para [SetParent entre processos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setparent).
Janelas maiores que a área disponível não são redimensionadas à força.

A tabela abaixo descreve o **assistente manual**, disponível em Aplicativos.

| Na tela de ações | Controle |
|---|---|
| Selecionar ação | Direcional e A / cruz |
| Editar campo | A / cruz sobre o campo; teclado da Vitrine |
| Atualizar a lista | X / quadrado |
| Usar foco/teclado na janela original | LB / L1 |
| Usar mouse na janela original | RB / R1 |
| Voltar à biblioteca | B / círculo ou PS / Xbox |

**Modo teclado:** direcional envia Tab/Shift+Tab; A envia Enter; B envia Esc;
X envia espaço. **Modo mouse:** analógico esquerdo move o cursor; A ou RT clica;
B clica com o botão direito; X envia Esc; LB/LT rolam para cima; RB rola para baixo.
Y abre o teclado da Vitrine também nos modos de teclado e mouse, para o campo que
estava em foco. O texto só é enviado se essa janela e esse foco ainda forem os mesmos.
PS/Xbox volta ao painel.
A janela original fica visível nos modos de entrada sintética. O cursor usado é o
cursor do Windows; um cursor gráfico próprio ainda é uma melhoria pendente.

**Teclado na tela:** A digita; X apaga; Y alterna maiúsculas; LB insere espaço;
RB alterna símbolos; Menu confirma; B cancela. Campos de senha ficam mascarados.
O assistente não lê o valor existente de nenhum campo, não registra senhas e não
guarda os textos em preferências. Confirmar um campo altera o campo; não envia o formulário.

Um jogo identificado desativa a tradução para mouse/teclado. Interfaces de erro
reconhecidas dentro da instalação oferecem reinício, biblioteca e janela original.
Relatórios do aplicativo não são apagados. O assistente não intercepta todos os
tipos de falha: diálogos do Windows e processos externos sem associação confirmada
podem exigir ativação manual.

## Compatibilidade

UIA depende do que cada aplicativo publica. Win32/WinForms, interfaces web com
acessibilidade e controles próprios podem expor conjuntos diferentes de ações.
Há limite de 512 elementos visitados, 96 ações e orçamento cooperativo de 1,4 s.
Um auxiliar sem resposta é encerrado após 2,5 s, preservando jogo e painel.
Uma ação com resultado incerto nunca é repetida automaticamente.

Janelas com privilégios superiores aos da Vitrine e áreas de trabalho protegidas,
inclusive UAC, são recusadas. A Vitrine não se eleva automaticamente.
O aplicativo precisa rodar na sessão normal para receber entrada. O assistente não
injeta DLLs em jogos, não modifica anti-cheats e não impede atalhos do sistema.
O modo opcional [Jogo da TV sem foco](DUAS-TELAS.md) é um componente separado do
assistente e usa uma DLL apenas nos perfis admitidos pelas verificações de compatibilidade.
GameInput pode coexistir com atalhos do Windows; o botão Guide depende também do
controle, driver e configuração do sistema. Não há garantia de 1000 Hz para todo controle.

## Perfis

Os perfis distribuídos estão em `launcher_profiles/builtin.json` e são incorporados
na compilação. Acréscimos locais podem ser colocados em
`%LOCALAPPDATA%\Vitrine\launcher_profiles.json`, uma lista com o mesmo formato:

```json
[{"name":"Meu launcher","executables":["MeuLauncher.exe"],"preferred_names":["Jogar","Play"],"crash":false}]
```

O nome do executável é exato; curingas e caminhos não são aceitos.
O campo opcional `window_classes` limita quais janelas do executável são launchers.
Sem esse campo, o executável inteiro é tratado como launcher dedicado. Isso permite
separar launcher e jogo dentro do mesmo PID. `mouse_classes` identifica superfícies
sem ações acessíveis para o assistente manual. O nome preferido
apenas posiciona a seleção. IDs de automação não verificados de launchers reais
não são inventados. Os testes usam um launcher WinForms descartável; não certificam
todas as versões de Steam, EA, Ubisoft, Rockstar ou REDlauncher.

## Desenvolvimento e testes

`cargo test --bins`, `cargo build --release --bins` e `python scripts/bridge-smoke.py`.
Os testes criam suas próprias janelas em integridade média. Não usam contas,
launchers ou jogos reais do usuário. O assistente verifica UIPI antes de operar.
GameInput 3.5.270 vem do NuGet Microsoft.GameInput, com header/lib exatos e hashes
em `vendor/gameinput/provenance.json`. O instalador inclui o MSI oficial assinado.

A ativação usa primeiro a API normal do Windows. Quando o painel ainda não ganhou
foco, ele registra F24 temporariamente, encaminha a ação do Guide à própria janela
e remove o registro assim que recebe o atalho. Se F24 já estiver ocupado, se houver
modificadores do teclado pressionados ou se o Windows recusar a entrada, esse
caminho não injeta a tecla. Não altera o Registro nem a política global de foco.
A fila do renderer nunca é anexada à fila de outro processo. Comandos de retomada
antigos são invalidados quando chega um pedido mais recente de ativação.
Por até 500 ms, a transição só volta a tentar se a janela recém-deixada retomar
foco. Um aplicativo diferente, a opção de retomar o jogo ou o fim desse prazo
cancela a tentativa. Não há disputa permanente por foco.
O teclado virtual primeiro libera o painel,
aguarda a ativação do destino por até 250 ms no worker e só envia texto ao campo
original ainda válido. A confirmação de foco segue a
[orientação da Microsoft](https://devblogs.microsoft.com/oldnewthing/20161118-00/?p=94745).

Alguns providers WinForms bloqueiam `Invoke` enquanto um diálogo modal está aberto.
Nesse caso, LB permite usar Tab/Enter/Esc na janela original; o painel continua
responsivo. Isso foi reproduzido no teste, não tratado como compatibilidade perfeita.

A medição do GameInput usa os timestamps das leituras, em microsegundos, em vez
do intervalo entre iterações do consumidor. O histórico preserva pressionamentos
rápidos. A idade da leitura é convertida para o relógio QPC antes de entrar na
fila do renderer. Referência: [timestamps do GameInput](https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/input/gameinput/interfaces/igameinputreading/methods/igameinputreading_gettimestamp).

## Validação da versão 1.5.0 — 08/09/2026

Build x64 AVX2, `--release --bins`, LTO completo, sem PGO, na máquina de
referência descrita no README. Capturas conferidas em 3840×2160 e 1280×720.

- `cargo test --bins`: 189 testes aprovados (186 do aplicativo e 3 do auxiliar).
- `scripts/bridge-smoke.py`: Invoke, Toggle, texto, senha sem leitura, filtro de
  desabilitados, geração antiga, identidade de janela e atualização de checkbox.
- `scripts/bridge-ui-smoke.py`: 10 verificações na UI DX12, incluindo os efeitos
  reais do teclado virtual e do mouse, diálogo modal e bloqueio por perda de foco.
- `scripts/bridge-session-smoke.py`: launcher → jogo filho → painel → jogo → saída;
  Guide também cancelou um provider bloqueado sem repetir sua ação.
- `scripts/session-smoke.py`: execução, retorno, retomada, fechamento do jogo
  anterior na troca e retorno quando o segundo jogo termina.

| Medição | Resultado |
|---|---|
| Rolagem sintética, 5.000 itens, 2560×1440 | 0,186 ms mediana; 0,234 ms p95 de trabalho/quadro sem a espera explícita do DXGI |
| Intervalo entre apresentações nessa carga | 2,774 ms mediana; 2,920 ms p95 |
| Uso de CPU durante rolagem, processo inteiro | 16,40% de um núcleo em 10 s |
| Repouso, 547 itens | 3 quadros em 10,03 s; contador de CPU arredondou para 0,00% |
| Abertura até a primeira apresentação, cache quente | 327–345 ms nos dois cenários |
| Descoberta UIA do fixture, 12 amostras | 18,49 ms mediana; 18,95 ms máximo |

Os cenários de desempenho usam perfil isolado, sem contas nem cache de capas de
jogos. Não são uma nova comparação de DirectStorage ou uma prova de ausência de
pop-in com milhares de capas reais. A espera do driver/monitor e a latência física
não estão incluídas no tempo de trabalho por quadro. O zero arredondado de CPU
não significa custo físico nulo.

Os testes de sessão observaram o retorno pelo Guide em aproximadamente 25 ms,
com uma sonda que consulta o foco a cada 25 ms. Portanto esse número só confirma a
transição; não mede HID→pixel. As ações são injetadas no consumidor de eventos do
aplicativo. O backend observado foi XInput, sem sequência física de relatórios de
um controle: 1000 Hz, Bluetooth/USB, Guide físico e todos os modelos de controle
continuam precisando de validação no hardware correspondente.

Relatórios locais: `artifacts/bridge-test/` e `artifacts/session-smoke/`.
Esses perfis e executáveis descartáveis não entram no instalador.

## Validação 1.8.1 — 09/09/2026

As classes reais do launcher SOTTR e de suas opções foram inspecionadas localmente.
A bancada descartável reproduziu launcher e jogo dentro do mesmo PID, sem ações
UIA no launcher, incluindo diálogo nativo, clique via controle, prazo de 15 s e
retorno pelo Guide. A função de posicionar/restaurar janelas externas utiliza
[SWP_ASYNCWINDOWPOS](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos),
para a thread DX12 não esperar por uma janela travada.

Perfis personalizados são lidos uma vez e compartilhados com a detecção de sessão.
O arquivo continua limitado a 64 KiB/32 perfis; nomes de executável e classes têm
validação e limites. Contas Steam/EA compartilhadas não são encerradas por nome.

[Rotina de testes ocultos](TESTES.md). Testes interativos já executados não são
apresentados como validação de mouse físico em uma janela minimizada.
