# Sistema e sessão — Vitrine 1.8.0

Estas mudanças integram o instalador 1.8.0. O instalador anterior 1.7.0 não as contém.

## Implementado

- Histórico local: última execução, duração e número de sessões. A Home prioriza
  jogos usados recentemente; a Biblioteca continua restrita a instalações.
- Recuperação de sessão: após reiniciar o painel, a Vitrine reassume o jogo somente
  se PID, instante de criação e caminho do executável ainda corresponderem ao
  registro salvo. Não abre outra cópia e não encerra processos sem essa identidade.
- Configurações → Sistema: resolução/frequência, Wi-Fi, destino de downloads e
  inicialização, atualizações e saída de áudio. O trabalho de sistema ocorre num worker, fora da renderização.
- Mudança de vídeo com confirmação independente do DX12 e reversão em 15 segundos.
  O registro de reversão é gravado antes de alterar o modo. Se o auxiliar falhar,
  a abertura seguinte também tenta restaurar o modo anterior.
- Wi-Fi por Native WLAN: perfis salvos, redes abertas e redes pessoais compatíveis,
  teclado pelo controle e senha protegida por `zeroize` na passagem entre serviços.
  O Windows armazena o perfil por usuário; a Vitrine não salva a senha nas preferências.
- Modo console por conta usando a política documentada `CustomShell`, disponível
  também no Windows Pro. Exige instalação em Program Files e confirmação explícita.
  A configuração anterior fica registrada para restauração. O instalador não ativa
  esse modo automaticamente. Não configura login automático nem muda segurança/UAC.
- Recovery com reiniciar/desligar/restaurar desktop, sempre com confirmação inicial
  em Cancelar. No modo console, fechar o painel abre a Recovery.
- A desinstalação verifica políticas carregadas e registros de modo console de
  outras contas. Recusa remover os binários enquanto uma conta ainda depender deles.
- Menu rápido: captura PNG, gravação do jogo com áudio e painel de CPU/RAM.

## Captura

Windows Graphics Capture seleciona somente a janela verificada do jogo. O vídeo
usa FFmpeg em processo separado, iniciado suspenso e associado a um Job Object
com `KILL_ON_JOB_CLOSE` antes de executar. O jogo nunca entra nesse Job Object.
Saída: Imagens/Vitrine e Vídeos/Vitrine; nomes únicos, sem sobrescrever capturas.

O áudio usa WASAPI por processo e descendentes, sem microfone e sem recorrer à
captura de todo o desktop. Requer Windows build 20348 ou posterior. O pipe aceita
somente o PID do codificador criado pela Vitrine, recusa clientes remotos e tem
I/O assíncrona cancelável. Memória de áudio limitada a um buffer de 64 KiB e ao pipe.

A seleção tenta NVENC, AMF, QSV e OpenH264, após uma codificação curta de prova.
O caminho NVENC utiliza diretamente os frames D3D11 do WGC; QSV/OpenH264 têm
transferência para memória de CPU. Esse subsistema não substitui o renderer DX12
do painel nem usa DirectStorage para gravar vídeo. DirectStorage continua servindo
ao carregamento de recursos BC7.

NVENC precisa da configuração sem espera por quadros futuros neste pipeline.
Com a fila padrão, a bancada parava após 2–4 quadros e aproximadamente 0,2 s de
áudio. Com B-frames/lookahead/delay desativados, gravou os 5,29 s esperados e
encerrou normalmente. Não é uma afirmação geral de que essas opções melhoram
todo tipo de codificação.

## Validação realizada

226 testes de unidade passando (incluindo os binários auxiliares).

| Teste | Evidência |
|---|---|
| Reiniciar painel com jogo aberto | `scripts/session-recovery-smoke.py`: identidade recuperada, sem duplicar sessão; identidade adulterada recusada |
| Menus nativos em 4K | `scripts/system-panel-smoke.py`: teclado, cancelamento, destino salvo e confirmação de boot com hardware simulado |
| Vídeo seguro | `scripts/display-preview-smoke.py`: modo atual 2560×1440/360 Hz, cancelar e expirar em 15 s restauram sem persistir nova configuração |
| Recovery | `scripts/recovery-smoke.py`: falha de abertura, travamento, tentativas limitadas, preservação do jogo, diagnóstico, DX12/WARP |
| Captura PNG | `artifacts/capture-smoke/1788923122195795700/result.json`: 2560×1440 reais da janela de teste |
| Gravação com áudio | Mesmo resultado: H.264/AAC, 5,288 s, áudio não silencioso (RMS 44,54 em PCM de 16 bits) |
| Fechamento/crash | Jogo fechado finaliza vídeo; crash do painel encerra o encoder e preserva o jogo |
| Layout de desempenho | Captura DX12 3840×2160, CPU/RAM de processos verificados, atualização solicitada uma vez por segundo com página aberta |

Os testes de mídia usam ativação e comandos sintéticos de Win32 para permitir
inspeção sem depender do foco da ferramenta de trabalho. Não medem latência
física do controle nem sincronização audiovisual com equipamento externo.

## Limites ainda não validados

- Nenhum login real com a política de shell foi executado nesta máquina. Os testes
  de escrita/restauração usam uma chave isolada, e o shell da conta atual foi preservado.
- O host não tinha redes Wi-Fi disponíveis. Conexão real, WPA3, roaming e redes
  corporativas precisam de bancada. Redes empresariais não são configuradas por senha simples.
- Mudança para outro modo físico, confirmação de persistência e recuperação após
  queda de energia exigem bancada adicional; o teste automático usou o modo já ativo.
- AMF/QSV/software têm seleção implementada, mas só NVENC foi exercitado aqui.
- Gravação HDR, sincronização audiovisual precisa e sessões longas ainda precisam
  de validação. O vídeo atual é SDR, até 60 FPS. Não existe medidor universal de FPS do jogo.
- Ainda faltam galeria por controle, pareamento, gestão
  completa de jogos/volumes, provisionamento de conta e
  retomada de jogos suspensos. Esta entrega não fecha o roadmap de console.

## Referências

- [CustomShell / edições e chave oficial](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-winlogon#customshell)
- [Modos de vídeo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-changedisplaysettingsexw)
- [WLAN e consentimento](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes)
- [Captura de áudio por processo](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
- [Origem do runtime de mídia](../vendor/media/NOTICES.md)

## Atualização e instalador

O instalador foi testado com identidade isolada em Program Files: hashes, Registro,
atalhos, abertura 4K sem terminal, reinstalação e desinstalação preservando dados.
Evidência: artifacts/installer-console-smoke.log.

Atualização por slots e reversão estão implementadas após 1.7.0; detalhes e limites
em [ATUALIZACOES.md](ATUALIZACOES.md). O teste de processos
artifacts/update-recovery/1788924749754493500/result.json passou em cinco cenários.
A tela e seus botões passaram em artifacts/system-panel/1788924736899314700/result.json.

## Saída de áudio

Sistema → Áudio lista saídas de reprodução ativas. A seleção afeta jogos e mídia;
microfone, saída de chamadas e volumes permanecem como estavam. O worker verifica
a identidade e o estado do endpoint antes de aplicar. Falhas parciais restauram
os valores anteriores sem sobrescrever uma escolha concorrente de outro app.

A enumeração usa MMDeviceAPI documentada. A troca do padrão usa IPolicyConfig,
uma interface que não integra o SDK público; sua disponibilidade é verificada
em runtime. Referência de ABI: [EarTrumpet IPolicyConfig](https://github.com/File-New-Project/EarTrumpet/blob/master/EarTrumpet/Interop/MMDeviceAPI/IPolicyConfig.cs).
Se não estiver disponível, o menu informa a limitação e não habilita a seleção.
Alguns jogos não acompanham a troca de saída e precisam ser reabertos.

Validação: --audio-output-check chamou o backend real nesta máquina mantendo os
valores atuais (1 saída conectada). A troca física entre duas saídas não foi
exercitada. O teste de UI usou três endpoints simulados e revisou a tela 4K.
Testes de transação cobrem falha parcial e alteração concorrente.
