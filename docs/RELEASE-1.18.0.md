# Tungsten 1.18.0 — o jogo na frente, o FPS certo, a Steam que não congela e updates do Xbox

Uma versão de consertos no que mais se usa: abrir o jogo, medir o FPS, a biblioteca da Steam
e os jogos da conta Microsoft.

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**O jogo na frente e em tela cheia**

- Com um jogo aberto, a frente é dele. Erro, retomada que falhou ou outra janela tomando a
  frente não deixam mais o jogo atrás do Tungsten; só o botão do guia abre o painel por cima.
- O jogo precisa FICAR na frente para a retomada contar. O Windows chegava a mostrá-lo por
  10 ms e desfazer a troca, e o Tungsten dava por feito.
- Jogo aberto pela Steam ou por um launcher ganha permissão de foco ao abrir. Sem ela ele
  nascia atrás, e um jogo em tela cheia exclusiva que nasce sem foco cai para janela.
- A janela com borda vira tela cheia na tela do console, mesmo que tenha aberto na outra.
- Trocar a tela do console (ou mudar o arranjo de monitores) leva o jogo junto. Tela cheia
  exclusiva fica onde está e o Tungsten avisa: movê-la já derrubou um jogo.

**EasyFPS**

- O número estava errado, e crescia: num jogo a 100 quadros por segundo ele mostrava 156 e
  subia a cada segundo. Eram quatro defeitos no ajudante: o horário do quadro vinha em outro
  relógio, chamadas de teste do jogo contavam como quadro, duas superfícies do mesmo jogo se
  somavam e o último segundo chegava pela metade.
- Conferido com apresentadores de ritmo conhecido: 30, 100 e 240 por segundo leem exatamente
  30, 100 e 240, também com chamadas de teste e com uma segunda superfície.
- Ao ligar o EasyFPS nesta versão o Windows pede permissão uma vez, para trocar o ajudante.

**Steam**

- A biblioteca da conta parava no primeiro dia. O login não ficava salvo (a janela fechava
  antes de o navegador gravar os cookies), a renovação silenciosa abria a loja deslogada e a
  lista nunca mais atualizava. Agora o Tungsten guarda os cookies do login e os devolve na
  renovação. **Entre na Steam de novo uma vez** (Configurações → Xbox) para valer.
- O pedido da biblioteca inclui as licenças gratuitas e os jogos que a Steam omite por padrão.
- Download pela Steam: a barra aparece desde o zero, com a etapa e a velocidade. Quando a
  Steam põe o jogo na fila e não baixa, a ficha diz por quê (um jogo aberto, ou a fila dela
  pausada) em vez de um "Baixando… 0%" parado.

**Jogos da conta Microsoft**

- Atualizações. O Tungsten compara a versão de cada jogo instalado com a da loja. Havendo
  versão mais nova, a ficha mostra "Atualização disponível · x → y" e o botão **Atualizar**,
  que baixa só os arquivos que mudaram, na mesma pasta.

**Limites conhecidos**

- A renovação do login da Steam e a contagem de jogos com o pedido novo não foram conferidas:
  dependem de um login novo, que só você faz.
- O Tungsten ainda não destrava sozinho a fila da Steam; ele só diz que ela está parada.
- O botão Atualizar não foi visto com um jogo desatualizado: os instalados nesta máquina
  estavam em dia. A leitura das versões (instalada e da loja) foi conferida em dois jogos.
- Frente e tela cheia foram testadas com janelas no lugar de jogos; levar o jogo para outra
  tela só tem teste de unidade (havia um monitor só).
- O EasyFPS segue sem contar jogos em Vulkan e OpenGL.
- Mouse e controle físicos não foram testados nesta rodada.
