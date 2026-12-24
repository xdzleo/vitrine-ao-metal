# Tungsten 1.19.0 — mods do Nexus, ventoinhas no menu, bateria do GameSir e a ficha nova

Uma versão de coisas novas: mods direto do Nexus pelo controle, a bomba e os fans no menu
rápido, a bateria do controle GameSir à vista, os downloads da Steam com barra e uma ficha de
jogo redesenhada.

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Nexus Mods**

- Nos Ajustes do jogo, a linha **Nexus Mods** abre a lista de mods do jogo: mais endossados,
  mais baixados, atualizados e novos, com busca (Y) e páginas (LT/RT), tudo pelo controle.
- A instala com as dependências que o autor declarou, em cadeia e na ordem; o que é de fora do
  Nexus aparece no fim, com o endereço. A num mod instalado remove e devolve os arquivos que ele
  tinha sobrescrito.
- Instaladores com opções (FOMOD) abrem uma folha, um passo por vez. Mod com mais de um arquivo
  pergunta quais instalar. Nos jogos da Bethesda, os arquivos vão para `Data` e o plugin entra no
  `plugins.txt`.
- Conteúdo adulto aparece, marcado com "18+".
- As fotos de cada mod passam pelos lados do direcional. Elas são lidas da página do mod por um
  Chrome escondido numa área de trabalho à parte, que nunca toma a frente da tela.
- **MENU entra no site do Nexus**, para as fotos de mod 18+, que o site só mostra a quem está
  logado. O login fica guardado (protegido pelo Windows) e é renovado a cada leitura.
- O download do mod aparece com barra, %, velocidade e tamanho na própria tela do Nexus e na tela
  de Downloads.
- Para baixar, cole a chave da sua conta Nexus com X. Conta gratuita baixa por um clique no site
  (regra do Nexus); Premium baixa direto.

**Ventoinhas no menu rápido**

- Opção nova **Ventoinhas · bomba e fans**: a bomba do water cooler e todas as fans, cada grupo no
  automático da BIOS ou num % fixo (lados de 5 em 5%, A alterna). Embaixo, a RPM e o % de cada
  canal.
- Feito para o chip Nuvoton NCT6701D (ROG Crosshair X870E Apex) e o NCT6799D, portado do
  LibreHardwareMonitor, o motor aberto que o FanControl usa. Passa pelo mesmo ajudante elevado do
  EasyFPS e pelo PawnIO.
- Proteções do lado do ajudante: a bomba nunca abaixo de 30%, os fans nunca abaixo de 20%, e com a
  CPU acima de 90 °C tudo vai a 100% até ela voltar a 80 °C. Ao fechar o Tungsten, tudo volta ao
  automático da BIOS; a escolha volta quando ele abre.
- Na primeira vez o Windows pede permissão uma vez, para trocar o ajudante.

**Bateria do controle GameSir**

- A porcentagem da bateria do GameSir aparece na tela inicial, embaixo do nome do perfil, e no
  menu rápido, ao lado do relógio. Verde carregando, vermelha com 20% ou menos.
- O Windows sempre diz "cheio" para esse controle; o Tungsten pergunta ao receptor do jeito que o
  GameSir Connect pergunta, a cada 30 segundos.

**Downloads da Steam com barra**

- Qualquer download da Steam ganha a barra, não só o que é pedido pelo Tungsten: jogo instalado
  pelo cliente Steam, atualização de jogo instalado e download que continuou depois de reabrir o
  Tungsten. Jogo de fora da biblioteca aparece com o nome que a Steam dá.

**A ficha do jogo**

- Redesenhada: palco mais suave, título com sombra, pílulas de gênero e controle, cartões de vidro
  com ícones e o painel de conquistas ocupando o resto.
- Tempo para zerar (HowLongToBeat: história, com extras e 100%) e as notas do Metacritic (crítica e
  usuários).
- A API gráfica do jogo instalado (DX12, DX11, Vulkan…), lida do executável, e o tamanho da pasta.
- As avaliações da Steam voltaram: o endereço antigo passou a redirecionar para a loja.

**Limites conhecidos**

- Baixar e instalar um mod com uma conta Nexus de verdade não foi testado, nem o login no site:
  dependem da sua conta. As fotos de mod 18+ também dependem de "conteúdo adulto" ligado na conta.
- No instalador com opções, condições sobre a versão do jogo são tratadas como atendidas e as
  imagens das opções não aparecem. Coleções do Nexus não entram.
- As ventoinhas foram testadas no chip de verdade (leitura, fans a 50%, bomba a 60% e a volta), mas
  não pelo caminho completo do menu com o ajudante novo. Com o FanControl aberto, os dois brigam: a
  página avisa.
- A bateria do GameSir só foi vista em 100%, com o G7 Pro 8K; carregando, bateria baixa e outros
  modelos não foram vistos.
- A barra dos downloads da Steam não foi vista andando: não havia download nesta máquina.
- A API gráfica é lida do arquivo, não medida com o jogo aberto.
