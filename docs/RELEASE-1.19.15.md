# Tungsten 1.19.15 — temas, o PS5ish e os emuladores prontos para jogar

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Temas**

- **Configurações > Temas**: o Tungsten de sempre ou o **PS5ish**, a dashboard inteira
  trocada, refeita a partir do tema PS5ish do Playnite (de David Griggs, licença MIT).
- O PS5ish vem com as imagens, os ícones, a abertura, os sons e a música dele, sem alteração: a
  loja com a foto original, a fileira de jogos entrando com os mesmos tempos, o som de navegação a
  cada troca de foco e a música de fundo, que pausa quando um jogo está na frente.

**Emuladores**

- **Jogo de console baixado já abre**: ao terminar o download de um jogo de PS2 (ou de qualquer
  outro console), o Tungsten instala e configura o emulador dele, se ainda não houver um. Antes, sem
  o emulador instalado, o jogo nem aparecia nos Clássicos.
- **Cada emulador vem configurado**: controle do Xbox mapeado, tela cheia, sem assistente de
  primeira execução, sem perguntar ao sair e sem pausar quando o Tungsten fica por cima. No PS2,
  os patches de tela larga e de sem entrelaçamento de cada jogo, quando existem, e a resolução
  interna escolhida pela placa de vídeo. No Xbox 360, um perfil local, sem o qual o jogo não salva.
- **Os jogos de Switch abrem**: o Ryujinx se recusa a rodar como administrador, e o Tungsten roda
  assim. Os emuladores agora abrem com as permissões normais da conta.
- O receptor GameSir aparecia como até três controles fantasmas no PS1 e no PS2; eles agora usam
  XInput, e o Jogador 1 é sempre o controle de verdade.

**Conquistas**

- **PS1 e PS2**: a conta do RetroAchievements (Configurações > Emuladores) vale também no
  DuckStation e no PCSX2, e o aviso do Tungsten aparece por cima do jogo.
- **PS3 e Xbox 360**: os troféus do RPCS3 e as conquistas do Xenia aparecem na ficha do jogo e no
  aviso durante a partida.
- **Switch, pelo TrophyNX**: conquistas para 78 jogos de Switch, lidas do save do Ryujinx e do
  Lichii. Aviso na hora em que aparecem e a lista na ficha do jogo. O motor do TrophyNX (GPL-3.0)
  vem junto, sem alteração, com a licença dele.

## Validação

- 728 testes automáticos no painel e 105 nos programas auxiliares, nenhuma falha.
- Controle simulado: 100 mil partidas de botões aleatórios, sem travar.
- Os seis emuladores baixados das fontes oficiais numa pasta descartável abriram sem nenhuma caixa
  de diálogo, com o controle aceito (a única que resta é a das chaves do Switch que faltam, e o
  Tungsten avisa antes).
- O vigia de conquistas do Switch testado de ponta a ponta com um save simulado.
- Não testado: um jogo real com conquistas (sem jogos nem BIOS na máquina de teste), a entrada com
  uma conta real do RetroAchievements dentro do DuckStation e do PCSX2, e a música do PS5ish num
  alto-falante.

## Limites conhecidos

- BIOS do PlayStation e chaves do Switch não vêm com o Tungsten: são do console de quem joga.
- No PS5ish, em telas que não são 16:9, os anéis da abertura não são elipses; as capas ficam em
  cache a 512×768.
- A foto da loja do PS5ish traz artes de jogos de terceiros, e o logotipo da abertura é o da
  PlayStation: são marcas dos donos delas.
- Os da 1.19.14 continuam.
