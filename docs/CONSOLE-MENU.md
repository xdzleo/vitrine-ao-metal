# Home e menu rápido — 1.7.0

As Configurações foram redesenhadas na 1.8.3. Consulte [navegação e visual das
Configurações](SETTINGS-CONSOLE.md) para o comportamento atual das duas colunas.

A abertura normal agora entra na Home. Biblioteca, catálogo, fila, assistente de
aplicativos, configurações e energia são alcançáveis pelo controle. Confirmar
um cartão abre sua ficha; o mesmo evento não é reaproveitado para iniciar o jogo.

## Durante o jogo

PS/Xbox abre o menu rápido da dashboard. Retomar, B ou um segundo PS/Xbox volta
à mesma sessão. Ir para Home mantém o jogo aberto. Fechar jogo pede confirmação,
começando em Cancelar, e usa o dono de sessão já verificado. Ao terminar, volta
para a Home. Um título sem capa correspondente não recebe a capa de outro jogo.

Este é um painel da própria dashboard, não código injetado no jogo nem composição
sobre fullscreen exclusivo. A captura de tela do jogo, gravação, estatísticas
do jogo e atalhos de áudio por aplicativo continuam pendentes.

## Áudio e energia

Volume/mudo controlam a saída padrão `eRender/eConsole` pelo Core Audio. Também
podem ser acessados em Configurações → Som → Volume do console. Esquerda/direita
ajustam 5 pontos percentuais; confirmar alterna mudo. A TV/fone atual e seu estado
aparecem na tela. Não é necessário abrir o mixer do Windows.

Há um worker MTA, fila limitada a 32 comandos e notificações de volume/dispositivo.
Callbacks só sinalizam um evento; não bloqueiam, não fazem COM e não alocam.
O renderer consulta um indicador atômico e recebe o retrato somente quando muda.
Sem mudança, o worker espera indefinidamente, sem temporizador de consulta.

O volume de software pode ser ignorado por jogos em áudio exclusivo; controles
de hardware dependem da saída. Trocar a saída padrão e volumes por aplicativo
ainda não foram implementados. Referência: [EndpointVolume e callbacks](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudioendpointvolumecallback).

Desligar/reiniciar utilizam `ExitWindowsEx`, com privilégio de desligamento
habilitado apenas durante a chamada e restaurado depois. A confirmação começa
em Cancelar. Não são usados `EWX_FORCE` ou `EWX_FORCEIFHUNG`; aplicativos podem
vetar o encerramento. Sair da Vitrine preserva o jogo. Referência:
[encerramento documentado do Windows](https://learn.microsoft.com/en-us/windows/win32/shutdown/shutting-down).

## Renderer e dados

As telas usam a lista de instâncias, arena, fontes, símbolos oficiais e atlas
BC7 residentes já existentes. Mantêm uma chamada DX12 de desenho. O código de
layout novo não consulta o sistema, decodifica imagens ou aloca coleções.
O cache da Home guarda até seis índices e é atualizado quando a biblioteca muda;
catálogo e histórico Xbox sem instalação não entram nessa lista.

## Verificação

- `cargo test --bins`: navegação, confirmação, limites da fila/volume, isolamento
  de processos e exclusão de títulos não instalados.
- `scripts/console-smoke.py`: entrada pelo tratador nativo, rotas, volume/mudo,
  três ações de energia simuladas e capturas DX12 em 1280×720 e 3840×2160.
- `--game`: jogo descartável real, Guide, retomar, cancelar fechamento e fechar.
- `--audio-probe`: leitura da saída real. Não altera volume/mudo.
- `--audio-check`: testa setters reais com os mesmos valores atuais e confere
  que o volume/mudo foram preservados.
- Os testes de UI substituem áudio/energia por uma implementação de teste. Não
  desligam/reiniciam o computador; um ciclo físico de energia não foi validado.
- Capturas de diagnóstico usam o alvo DX12 nativo. Não são imagens ampliadas de 720p.

## Resultado da validação

214 testes Rust passaram. A versão de release passou pelos roteiros de UI em
720p e 4K, pelo supervisor/recovery e pelo fluxo de duas janelas de jogo
descartáveis: abrir, retornar ao menu, retomar, trocar de jogo e detectar saída.
A saída HDMI real passou por `--audio-check`, preservando volume e mudo.
Os eventos do roteiro entram pelo tratador nativo; isso não mede o transporte
USB/Bluetooth de um controle físico nem a latência até o pixel do monitor.

### Desempenho da 1.7.0

Release sem PGO, nesta máquina, 2560×1440 a 359 Hz. Comparação ABBA, seis segundos
por rolagem, mesma biblioteca de 51 instalações e 49 capas BC7 locais:

| Medição | 1.6.0 | 1.7.0 |
|---|---:|---:|
| Mediana de trabalho por quadro, duas execuções | 0,186 / 0,189 ms | 0,184 / 0,173 ms |
| p95 de trabalho por quadro | 0,236 / 0,237 ms | 0,240 / 0,237 ms |

Os valores não mostram regressão material nessa carga, nem sustentam uma
promessa de superioridade universal. A carga sintética corrigida de **5.000
entradas**, oito segundos de rolagem, teve **0,172 ms de mediana**, **0,253 ms no
p95**, 0,392 ms no pior quadro e intervalo mediano de apresentação de 2,774 ms.
Reutiliza 49 imagens reais: não é um teste de 5.000 texturas diferentes. O
processo consumiu 15,42% de um núcleo durante essa rolagem. Primeiro pixel:
340,4 ms nessa execução; não é abertura abaixo de um milissegundo.

Em repouso, após cinco segundos para estabilizar, medindo dez segundos por
`GetProcessTimes`, a Home consumiu **0,47% de um núcleo** e o menu rápido
**1,09%**. O intervalo entre desenhos em repouso não representa FPS: as telas
só redesenham quando há mudança. Esses resultados não devem ser divulgados
como CPU zero ou latência física de 0,172 ms.

Roteiro: `scripts/console-bench.py`. Registros locais desta medição:
`artifacts/console-bench/1788879891167852300/`, incluindo `result.json`, logs de
cada execução e `settled-idle.json`.

## Correção da bancada anterior

Na 1.6.0, `--games 5000` só criava dados sintéticos se a varredura de instalações
estivesse vazia. Nesta máquina existiam 51 jogos: portanto a tabela anteriormente
rotulada como 5.000 não comprova esse tamanho. O mesmo vale para o rótulo 547 nos
ensaios de repouso daquela bancada. Os tempos medidos permanecem registros das
execuções, mas a quantidade informada estava errada.

Na 1.7.0, o modo de medição honra a quantidade solicitada, isola a lista sintética
das respostas de catálogo e registra tamanho inicial/final. A comparação entre
versões usa a mesma biblioteca real; a carga de 5.000 corrigida é identificada
separadamente. Tempo de processamento da UI não é latência física até o display.

## Ainda falta no produto

Boot sem Explorer para conta dedicada, reversão de atualização, recuperação do
vínculo com um jogo após crash, histórico persistente de execução, rede/display,
gerenciamento completo de apps/armazenamento, captura/gravação e suspensão de
jogos arbitrários permanecem no [roadmap](HYPER-CONSOLE.md). A 1.7.0 não provisiona
Winlogon, auto-login, UAC, políticas de segurança ou boot desta máquina.
