# Tungsten 1.19.2 — fichas completas dos jogos de console, launcher que não some e avisos do Windows pelo controle

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Fichas completas para os jogos de console do catálogo**

- Jogos de PS2, PS1, PS3, PS4, Switch, Xbox 360 e das outras plataformas do catálogo agora têm
  ficha: descrição, data, desenvolvedora, publicadora, gêneros, capturas de tela e arte de fundo.
  Vêm da base pública do LaunchBox, pela plataforma certa (a fonte "Rutracker Consoles" diz a
  plataforma de cada jogo, e agora o Tungsten lê).
- A ficha também mostra a nota do Metacritic daquela plataforma (e a dos usuários), o tempo para
  zerar do HowLongToBeat e as conquistas e troféus pelo Exophase, com nome, descrição e ícone.
- Jogo com página na Steam continua com a ficha da Steam; o LaunchBox só cobre quem não tem.
- Jogo de PC cujo nome na Steam leva um apelido ("Attack on Titan 2 - A.O.T.2") agora casa com a
  página da loja e ganha a ficha completa dela: arte, capturas e conquistas. Só casa com prova: o
  apelido é um nome alternativo do mesmo jogo no LaunchBox, ou a loja diz que é jogo (não DLC) e o
  ano bate. "Attack on Titan - Episode 2" não passa por "Attack on Titan".

**O launcher do jogo não some mais**

- O launcher do Cyberpunk 2077 desfazia o "sempre no topo" e ia parar atrás da tela, sobrando só
  uma moldura cinza que só fechava. Agora quem se ajusta é o Tungsten, que fica logo atrás da
  janela apresentada.
- Se o launcher some, se esconde ou é minimizado, a moldura sai da tela em vez de prender você.
- O botão Menu minimiza a janela apresentada.
- O prazo de 90 s não cancela mais a abertura enquanto o launcher está na tela esperando você.
- O tranco de alguns segundos ao abrir jogos, que vinha da varredura dos atalhos na 1.19.1, saiu
  da tela.

**Avisos do Windows pelo controle**

- Quando uma janela de aviso fica por cima da tela (caixa de erro, pedido de escolher um
  aplicativo), aparece "LB + RB Fechar aviso", e o LB+RB fecha. Se ela não obedecer, o segundo
  LB+RB insiste.
- O aviso "ms-gamebar" que aparecia ao apertar o botão Xbox em PCs sem o Game Bar não aparece
  mais.

**Overlay do jogo pelo controle (RenoDX e DLSS)**

- Com um jogo aberto, o menu rápido tem "Overlay do jogo · RenoDX e DLSS". Ela volta ao jogo e
  abre o menu do ReShade, onde ficam o RenoDX e os outros complementos. Lá dentro, o direcional
  anda, o A escolhe e o B volta; LB+RB+Start abre e fecha.

**Jogos da conta Xbox com anti-cheat**

- Jogo com anti-cheat (Gears of War: E-Day, por exemplo) não abre pela ponte do Tungsten, que
  troca peças da Microsoft que o anti-cheat recusa. Esses jogos vão para a página deles no app
  Xbox, que instala e abre do jeito oficial.

**Limites conhecidos**

- A navegação do overlay pelo controle só vale a partir da próxima vez que o jogo abrir. O menu é
  o do ReShade, em inglês. O DLSS só aparece ali se for um complemento do ReShade.
- Fichas de console: o texto vem em inglês, como no LaunchBox. Jogos fora da base dele continuam
  sem ficha. O Exophase só é lido pelo `curl` do Windows; sem ele, a ficha fica sem conquistas.
- Na primeira abertura, o Tungsten baixa a base do LaunchBox de novo (uns 110 MB) para montar as
  fichas.
- Na primeira vez que a ficha de um jogo de PC sem número da Steam é aberta, ela pode levar uns
  2 segundos a mais (é quando o apelido na loja é conferido, uma vez por jogo).
