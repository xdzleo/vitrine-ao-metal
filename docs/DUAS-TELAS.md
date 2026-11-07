# Duas telas e jogo sem foco

## Tela conectada, mas desativada no Windows

Configurações › Tela também lista saídas presentes no cabo e desativadas pelo modo
"Somente monitor 1". Apertar A nessa tela a ativa e a escolhe para o console. Na
abertura normal, a Vitrine também tenta reativar a tela escolhida anteriormente.
As telas já ativas permanecem no arranjo; uma tela reativada entra à direita.
Se não houver resposta no cabo, a Vitrine usa a principal como antes. Capturas e
testes ocultos nunca ativam saídas de vídeo.

O monitor é identificado pelo caminho estável do Windows, e não pelo número 1/2,
que pode mudar. Essa operação ativa a saída de vídeo; ligar fisicamente uma TV em
standby depende de ela manter a conexão HDMI disponível e de seus próprios ajustes.

## Aparelhos e controle

Em **Configurações › Controle e aparelhos**, cada aparelho tem uma tela escolhida.
Os controles enviados para outra tela deixam de navegar na Vitrine, inclusive pelo
botão Guia. Teclados e mouses continuam sendo do Windows: a separação física deles
ainda depende da etapa do driver Interception, que não foi instalada por esta mudança.

**Jogo da TV sem foco** vem desligado. Ao ligar, com duas telas ativas, a Vitrine
pode carregar seu componente de compatibilidade no jogo acompanhado pela sessão.
Quando o foco real está na outra tela, o jogo recebe respostas locais de foco e
ativação para continuar lendo o controle. O foco real do Windows fica com a outra
pessoa. Abrir o menu da Vitrine, desligar a opção ou perder a conexão com a Vitrine
desativa esse comportamento; não é preciso descarregar a DLL enquanto o jogo roda.

São distribuídos componentes próprios para x86 e x64. Não há alteração dos arquivos
do jogo, instalação de serviço ou driver, nem necessidade de reiniciar o Windows.

## Perfis iniciais e limites

A lista explícita está em `native/background/profiles.txt`: Batman Arkham Asylum,
City, Origins e Knight, Cuphead, Hollow Knight, Celeste, Stardew Valley, Undertale
e RetroArch, identificados pelos executáveis listados. Esses perfis delimitam a
primeira implementação; cada jogo real ainda precisa ser validado. Um nome parecido
ou um executável não listado não recebe a DLL.

O auxiliar recusa sinais conhecidos de anti-cheat na origem da sessão, nos caminhos,
na instalação e nos módulos carregados. Recusa também varredura incompleta, diretório
com reparse points, identidade de processo alterada, janela de outro processo ou
arquitetura incompatível. `start_protected_game`, Easy Anti-Cheat e BattlEye estão
entre os bloqueios. Essa detecção não certifica que um jogo é isento de proteção;
ela não serve para habilitar o recurso em jogos protegidos ou contornar anti-cheat.
Um módulo protegido detectado depois desativa o comportamento local e gera aviso.

Prefira tela cheia sem bordas. A implementação cobre consultas e mensagens Win32
de foco/ativação e `XInputEnable`, inclusive DLLs XInput carregadas mais tarde. Jogos
que exigem foco por outros caminhos (DirectInput exclusivo, SDL, GameInput ou lógica
própria) podem continuar pausando. Tela cheia exclusiva pode minimizar. Não se trata
de duas sessões independentes do Windows.

Durante o modo ativo, consultas de estado do teclado e mensagens de teclado/mouse
para a janela do jogo são neutralizadas, e o jogo não reposiciona nem prende o
cursor. Isso não substitui o isolamento de dispositivos pelo driver, nem certifica
todos os caminhos de Raw Input. O filtro de controles da Vitrine também não filtra
automaticamente os controles que cada jogo enumera.

## Diagnóstico e testes

O protocolo compartilhado tem 64 bytes e vincula PID, data de criação, janela e dono.
A Vitrine renova o lease a cada passagem da sessão; sem renovação por 2,5 segundos,
ou depois da saída do dono, os hooks ficam transparentes. Nenhuma tentativa é repetida
automaticamente após erro na mesma identidade de processo.

`cargo test --release --bins` compila os componentes e testa a lógica e persistência.
`scripts/game-background-smoke.py` verifica as DLLs reais com janelas ocultas de teste;
o modo com segunda tela simulada é identificado no relatório e não valida hardware,
controle físico, desempenho gráfico nem compatibilidade de um jogo comercial.

O motor de hooks é MinHook 1.3.4, revisão fixada em
`vendor/minhook/provenance.json`; a licença segue no instalador em `licenses/minhook`.
