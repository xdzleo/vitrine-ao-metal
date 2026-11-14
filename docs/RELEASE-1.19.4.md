# Tungsten 1.19.4 — menu rápido em tela cheia exclusiva, aba Recomp como o RecompLauncher e a fila de downloads consertada

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Menu rápido com o jogo em tela cheia exclusiva**

- O botão do menu rápido só abria às vezes. O Tungsten escutava o botão por um caminho do Windows
  (GameInput) que deixa de entregá-lo com um jogo em tela cheia exclusiva na frente: medido com o
  Lies of P, 21 apertos vistos pelo XInput e nenhum pelo GameInput. Agora o botão é escutado
  também pelo XInput, e o mesmo aperto visto pelos dois vale um.
- O menu abre sem o jogo sair da tela cheia. Um componente do Tungsten entra no jogo e faz ele
  continuar achando que tem o foco enquanto o menu está aberto, e o controle para de chegar ao
  jogo nesse meio tempo. Sem isso, o jogo saía da tela cheia exclusiva ao abrir o menu e entrava
  de novo ao voltar: duas piscadas e uma pausa.
- O menu fica por cima do jogo, e não só com o foco: a janela de um jogo em tela cheia exclusiva
  é "sempre no topo", e o menu ficava aberto atrás dela.

**Aba Recomp**

- "Instalado" que não estava: o port que vem como instalador (Inno Setup, NSIS, `.msi`) roda como
  instalador, e só fica instalado se o jogo aparecer. Pacote sem jogo dentro dá erro em vez de
  abrir uma ferramenta.
- "Falta o jogo": port instalado sem a cópia do jogo (a pasta só com o aviso de pôr os arquivos, o
  builder que nunca montou o jogo) deixa de constar como instalado e sai da Biblioteca. Com a
  cópia achada, o A prepara o jogo; sem ela, oferece baixar ou pede o caminho.
- A escolha do programa do jogo segue as regras do RecompLauncher. Imagens de disco `.iso` de
  Xbox, Xbox 360, PS2 e PSP são aceitas direto e extraídas com barra de andamento.
- Ajustes por jogo: com um port instalado em foco, o X abre a folha de ajustes (resolução, tela
  cheia, taxa de quadros…), para os 306 ports cujo perfil traz ajustes. Cada mudança é gravada no
  arquivo de ajustes do próprio jogo (TOML, INI ou JSON), linha a linha.
- A ficha do port ganhou "ANTES DE JOGAR", com os passos manuais que o catálogo traz.
- O código-fonte do RecompLauncher (GPL-3.0) está em `vendor/recomplauncher`, com a origem em
  `ORIGEM.md`.

**Fila de downloads**

- Pausar um download com a conexão parada: a pausa se desfazia sozinha segundos depois.
- Pausar um download que acabou de terminar o deixava "NA FILA" para sempre, trancando os de trás.
- Download sem caminho por aqui (1fichier sem Real-Debrid, por exemplo) ficava preso em "NA FILA".
  Agora a linha diz "NÃO BAIXA POR AQUI", com o motivo, e o A entrega ao navegador ou ao programa
  de torrent.
- Torrent pelo Real-Debrid com pastas: os arquivos mantêm o caminho. Antes, dois arquivos de mesmo
  nome em pastas diferentes viravam um, e a tarefa baixava o segundo sem parar.
- Nome com mais de 80 caracteres perdia a extensão e não era reconhecido para descompactar.
- Com mais de dez downloads prontos, um que ainda descompactava podia sair da lista.
- Tarefa na fila sem nada a baixar é concluída, em vez de ficar na frente das outras.

**Limites conhecidos**

- O componente do menu não entra em jogos com sinal de anti-cheat (EasyAntiCheat, BattlEye,
  Vanguard e outros da lista) nem em pastas de jogo com mais de 30 mil arquivos: neles o menu
  abre, com o pisca. A lista não cobre o VAC da Steam: um jogo com VAC recebe o componente.
- O menu sem piscar foi visto num jogo (Lies of P). O controle zerado no jogo vale para quem lê
  pelo XInput.
- Aba Recomp: nenhum instalador de port foi rodado até o fim nem um port foi instalado pela tela;
  as regras foram conferidas abrindo 27 pacotes reais sem executar. Os ajustes vêm em inglês, e o
  mapeamento de botões, os mods, as conquistas e os saves do RecompLauncher não foram trazidos.
- Fila de downloads: as correções têm testes, e os dois defeitos de pausa foram reproduzidos, mas
  nada foi conferido na tela com um download de verdade.
