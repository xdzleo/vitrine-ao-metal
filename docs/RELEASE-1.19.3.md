# Tungsten 1.19.3 — downloads da Steam que não param, pausar e cancelar que funcionam, e o seu status do Xbox no menu rápido

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Downloads da Steam**

- O Tungsten pausava a Steam sem querer. Para acompanhar o download, o auxiliar se apresentava à
  Steam como o jogo que estava baixando, e a Steam não baixa um jogo que está aberto: a barra
  congelava e a velocidade ficava em zero enquanto o Tungsten olhava. Medido num download real a
  ~140 MB/s: com o auxiliar antigo, 0 MB a cada 2 s; com o novo, a velocidade cheia.
- A velocidade da Steam passou a ser medida nos últimos segundos. A Steam atualiza os bytes aos
  saltos, e a medida de um segundo para o outro dava zero na maior parte do tempo.

**Pausar e cancelar downloads**

- O A (pausar) e o X (cancelar) não faziam nada em cerca de 3 de cada 8 downloads da fila, e nas
  linhas de instalação de repack: a tela decidia de quem era a linha pelos bits do número dela, e
  esses caíam no teste da Steam ou dos mods. Agora decide pela lista de onde a linha veio.
- O A num torrent em "BUSCANDO O TORRENT" ou "CONFERINDO" pausa. Antes ele mandava "tentar de
  novo" num download que já andava: a linha voltava para "NA FILA" com o torrent rodando por trás,
  e o próximo jogo começava junto.
- Cancelar durante a descompactação só a para, e o A continua de onde parou. Antes, cancelar no
  meio deixava nem o arquivo baixado inteiro (a descompactação o vai apagando) nem o jogo.

**O seu status do Xbox no menu rápido**

- O menu rápido mostra o seu perfil como os amigos veem: a foto, uma bolinha verde quando online,
  e "Jogando <jogo> · PC/Xbox", "Online", "Ausente" ou "Offline". Vem da API de presença do Xbox,
  lida ao abrir o menu e a cada 30 s enquanto ele está aberto.

**Limites conhecidos**

- O status do Xbox não foi visto na tela, só a resposta da API ("Offline", sem jogo). O caso
  "Jogando…" foi conferido com uma resposta montada. Sem conta Xbox, o cartão não aparece.
- O menu do Xbox e o app Xbox não contam como jogo: com só eles abertos, aparece "Online".
- A velocidade da Steam com o auxiliar corrigido não foi vista na tela do Tungsten, só medida.
