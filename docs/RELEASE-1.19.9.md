# Tungsten 1.19.9 — conquistas no menu rápido, Retomar para qualquer jogo e cracks de hypervisor

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.
> "Iniciar com o Windows" precisa do supervisor da 1.19.8 ou mais novo.

**Menu rápido**

- **Conquistas do jogo**: o painel da ficha (o anel com a porcentagem e os cartões) por cima do
  jogo aberto. Jogos da Steam e do Xbox pela conta; repacks pela lista da Steam do jogo, com o que
  o emulador já gravou como obtido. O direcional rola, B volta.
- Quando as conquistas do jogo não funcionam, o item fica apagado e diz o motivo (sem emulador da
  Steam, lista do emulador faltando…), em vez de abrir uma página vazia.
- **Retomar para qualquer jogo rodando**: sem jogo acompanhado, o Tungsten procura a cada 2 s um
  jogo aberto (que desenha em 3D, em tela cheia ou numa pasta de jogos) e passa a acompanhá-lo. O
  "Retomar" aparece também para jogo aberto por fora ou que a sessão perdeu de vista, e o tempo
  jogado conta. Navegadores, Discord, Steam, players de vídeo, OBS e o próprio Tungsten ficam de fora.

**EasyFPS**

- O consumo da placa de vídeo em watts ("GPU 62°C 87% 412 W"), no mostrador e na página de
  desempenho. Placas NVIDIA.
- O mostrador sobre o jogo virou uma cápsula de vidro: aro de luz, reflexo interno e a cor do FPS
  por trás do número.

**Cracks de hypervisor (InsaneRamZes e afins)**

- Configurações → Segurança → **Preparar para cracks de hypervisor**: roda o `VBS.cmd` do próprio
  jogo sem perguntas e depois oferece reiniciar. A mesma linha desfaz tudo o que ele mudou.
- Abrir um jogo assim sem o Windows preparado leva direto a essa linha, em vez do erro em inglês
  do carregador.
- O modo "Jogo da TV sem foco" não entra mais nesses jogos: a proteção do jogo acusava o
  componente com "Fatal error", também ao abrir o menu rápido por cima dele.

**Conquistas de repacks**

- O emulador GSE com a DLL comprimida (o do Phantom Blade Zero) é reconhecido, e a lista de
  conquistas é escrita antes de abrir o jogo. Sem ela, o emulador descartava todo desbloqueio.

**Início com o Windows**

- Abre logo depois do login (uns 2 s depois da área de trabalho), e não mais uns 40 s depois. O
  "Iniciar com o Windows" agora é uma tarefa agendada de logon, já como administrador; a entrada
  antiga do Run vira a tarefa sozinha.

## Limites conhecidos

- A página de conquistas do menu rápido e o item apagado não foram vistos na tela com um jogo
  aberto; foram exercitados por testes. A lista do repack foi lida de verdade no Phantom Blade Zero.
- Conquistas feitas antes de o emulador ter a lista não ficam registradas.
- O "Jogo da TV sem foco" não funciona em jogos com crack de hypervisor.
- O "Retomar" de jogo adotado depende de ele desenhar em 3D e estar em tela cheia ou numa pasta de
  jogos conhecida (Tungsten, Steam, XboxGames).
- O teste do instalador não foi rodado nesta versão.
