# Recuperação da Vitrine — 1.6.0

O atalho da Vitrine agora abre `vitrine_shell.exe`. Ele inicia o dashboard em
`vitrine.exe` e espera os eventos desse processo. A recuperação é uma janela
Win32 separada: não depende de inicializar DX12, DirectStorage, texturas BC7,
contas, downloads ou o código do dashboard.

## Pelo controle

Em **Configurações → Sistema → Abrir recuperação**:

- **Reiniciar painel:** pede o fechamento normal; após dois segundos sem resposta,
  encerra somente o processo do dashboard que o supervisor abriu e inicia outro.
- **Modo de compatibilidade:** abre o dashboard com DX12 WARP por software,
  DirectStorage e Reflex desativados apenas nessa execução. Serve para diagnóstico,
  não para avaliar desempenho ou jogar usando renderização por software.
- **Diagnóstico:** salva versão, códigos de saída e eventos do supervisor em
  `%LOCALAPPDATA%\Vitrine\diagnostico-recuperacao.json`. Não inclui tokens, contas,
  arquivos de conquistas, catálogo, argumentos de jogos ou saída do dashboard.
- **Encerrar Vitrine:** pede confirmação pelo controle. Jogos abertos permanecem.

Voltar cancela a confirmação ou retorna do diagnóstico. Na primeira tela, retorna
ao mesmo dashboard se ele ainda está respondendo. Também existe o atalho
**Recuperação da Vitrine** no menu Iniciar.

Os símbolos de Xbox e PlayStation são os mesmos originais licenciados da Valve,
convertidos para recursos ICO em várias resoluções, sem redesenhar a arte. A
preferência salva em Configurações → Controle também vale na recuperação.
O desenho usa a resolução ativa, incluindo 4K, com textos e foco para televisão.

## Comportamento diante de falhas

| Situação | Resposta |
|---|---|
| Dashboard fecha normalmente, código 0 | Supervisor encerra; não reabre o aplicativo |
| Processo falha | Duas novas tentativas: após 250 ms e 1 segundo |
| Terceira falha consecutiva | Recuperação por controle; não repete indefinidamente |
| Tentativa manual falha | Volta à recuperação, sem conceder outro ciclo automático |
| Painel apresentou e funcionou por 60 segundos | Renova o orçamento de tentativas |
| Primeira apresentação demora mais de 120 segundos | Recuperação; não mata o painel automaticamente |
| Loop da UI deixa de responder por 15 segundos | Recuperação; encerramento forçado exige ação de reinício |
| Computador suspende e retorna | Eventos de energia reiniciam o prazo; sono não é travamento |
| Executável ausente | Recuperação com indicação para reparar a instalação |
| Atalho aberto novamente | Ativa a instância existente para o mesmo perfil |
| Atualização/desligamento fecha o supervisor | Pede o fechamento do dashboard sem iniciar outro |

Um evento de primeira apresentação distingue janela criada de interface pronta.
O próprio loop da UI envia um sinal de progresso por segundo; uma thread auxiliar
não pode mascarar uma UI travada. Não há arquivo escrito nem chamada Win32 de
supervisão a cada frame. A espera reúne handles de processo, eventos e mensagens;
não faz varredura de processos ou polling de renderização. A thread de controle da
recuperação só existe enquanto essa tela está aberta. O objeto singleton do GameInput
é retido até o processo encerrar; a referência global impede recriação enquanto
leitores anteriores estão sendo finalizados. Callbacks e leitores continuam sendo
removidos quando a tela fecha.

O supervisor guarda o handle do filho; não usa `taskkill /IM`, PID como identidade
de um jogo, encerramento de árvore ou um Job Object que mataria jogos junto com o
painel. Os registros rotacionam ao exceder 256 KiB, com uma cópia anterior.

## Limites atuais

- A recuperação não substitui Winlogon/Explorer, não configura login automático e
  não transforma o instalador em provisionamento de uma conta de console. Esse
  passo também precisa de atualização com reversão e testes na edição alvo.
- Preservar o processo do jogo não é Quick Resume. Depois de um crash do dashboard,
  a reassociação automática da sessão de jogo e dos observadores de conquistas
  ainda precisa ser implementada. Não há promessa de continuidade desses serviços.
- WARP contorna a criação de um dispositivo DX12 no driver da GPU; uma falha global
  do Windows, falta de memória geral ou perda do display ainda pode impedir a tela.
- Os testes de navegação enviam eventos à janela/consumidor de ações; não medem
  USB/Bluetooth → pixels nem validam fisicamente controles de 1000 Hz.
- `vitrine.exe` continua disponível para ferramentas de diagnóstico. Só iniciar
  esse executável diretamente não instala o supervisor; os atalhos usam o caminho
  supervisionado. A proteção de instância única pertence a esse caminho.

## Reproduzir a validação

```powershell
cargo test --bins
cargo build --release --bins
$env:VITRINE_TEST_BIN = "$PWD\target\release"
python scripts/recovery-smoke.py
```

O teste cria perfis separados em `artifacts/recovery-test` e pequenos processos
descartáveis. Exercita saída normal, falha antes do DX12, limite de tentativas,
reinício manual, arquivo ausente, UI travada, preservação de um jogo falso, relatório,
confirmação/cancelamento, ícones Xbox/PlayStation, 720p/4K, botão em Configurações e
primeira apresentação real de DX12 na GPU e WARP. Exercita ainda seis reaberturas
consecutivas do leitor de controle no mesmo processo. A confirmação de relatório vazio
também cobre um problema encontrado com buffer UTF-16 vazio passado ao GDI.

As imagens 4K são rasterizadas pelo próprio renderer em um DIB de 3840×2160,
sem ampliar capturas de 1440p: o Windows pode ajustar uma janela ao monitor físico
conectado. A janela e seus botões são exercitados separadamente por mensagens e
entrada real do programa.

Capturas e resultados ficam nesse diretório; não entram no instalador. A build do
instalador inclui explicitamente os dois executáveis de interface e testa os
atalhos, registro, instalação, atualização e remoção sob uma identidade separada.

## Medições da build de produção

Rust 1.98, release AVX2 + fat LTO, sem PGO; RTX 5090 / Ryzen 9800X3D,
2560×1440 a 359 Hz. Comparação do mesmo dashboard 1.6.0 sem/com supervisor,
em ordem ABBA, 8 segundos por rodada e perfil isolado. Correção em 1.7.0:
a bancada manteve 51 jogos instalados; o rótulo anterior de 5.000 estava errado:

| Medida | Direto | Supervisionado |
|---|---|---|
| Trabalho por quadro, medianas das duas rodadas | 0,186 / 0,191 ms | 0,190 / 0,189 ms |
| P95 de trabalho por quadro | 0,242 / 0,246 ms | 0,242 / 0,241 ms |
| Intervalo mediano entre apresentações | 2,773 / 2,774 ms | 2,774 / 2,775 ms |
| CPU do dashboard em repouso, 51 jogos, 10 s | 0,47% de um núcleo | 0,31% de um núcleo |
| CPU do dashboard rolando | 14,06–15,03% de um núcleo | 12,30–19,13% de um núcleo |

A variação entre rodadas não permite afirmar ganho de desempenho. O novo supervisor
não alterou materialmente o tempo de processamento ou a cadência da rolagem nessa
carga. Abertura medida a partir do **processo filho**, até sua primeira apresentação:
327–340 ms nas rodadas de rolagem; não é a medição do boot completo do console.

O processo do supervisor, separado do dashboard, registrou 0,00% arredondado na
amostra curta de repouso oculto; isso não demonstra consumo físico zero. A recuperação
aberta marcou 1,56% de um núcleo em 3 s, incluindo seu leitor de controle e redesenhos.
A primeira amostra de repouso de uma build anterior teve um transiente de 15,93%;
por isso essa amostra não foi usada para alegar ganho. Os registros brutos permanecem
nos artefatos locais. Não são medições de controle físico até o pixel.

Validação: 207 testes Rust, roteiro de recuperação com seis reaberturas do leitor,
fluxo supervisionado de abrir/retomar/trocar/fechar jogos de teste e revisão das
superfícies 4K/720p. Reproduzir a comparação: `python scripts/recovery-bench.py`.

## Referências técnicas

- [Espera por processo e outros objetos Win32](https://learn.microsoft.com/en-us/windows/win32/procthread/synchronizing-execution-of-multiple-threads)
- [MsgWaitForMultipleObjectsEx](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-msgwaitformultipleobjectsex)
- [Limites do reinício padrão do Windows](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-registerapplicationrestart)
- [Vida útil do singleton GameInput](https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/input/gameinput/functions/gameinputcreate)
- [DX12 WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp)
- [Shell Launcher e edições suportadas](https://learn.microsoft.com/en-us/windows/configuration/shell-launcher/)

Correção do seletor de carga e medições por quantidade efetiva: [CONSOLE-MENU.md](CONSOLE-MENU.md).
