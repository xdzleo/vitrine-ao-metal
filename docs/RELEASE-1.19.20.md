# Tungsten 1.19.20 — GTA VI com conquistas no Xbox, a revisão de todos os módulos e conquistas que casam certo

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**GTA VI no PC (VODKA e emuladores parecidos)**

- **O GTA VI entra na Biblioteca sozinho**, com a capa da loja da Microsoft. A pasta vem da
  configuração do launcher do VODKA e é conferida pelo `MicrosoftGame.Config` do jogo. O Jogar
  abre o launcher do VODKA (é nele que ficam o DLSS, o perfil e a placa de vídeo); depois do Play,
  o Tungsten acompanha o jogo como em todo launcher.
- **As conquistas do mod Local Achievements** (Kindeeer, GPL-3.0) aparecem no aviso da tela, no
  menu rápido (com a porcentagem das que estão pela metade e a data das obtidas) e nas recentes do
  celular. Com o aviso do próprio mod ligado, o Tungsten não põe outro por cima: vai só para o
  celular. Os nomes, em português, são as listas do mod.
- **E vão para a conta do Xbox**, no título do GTA VI (7952987A), casadas pelo NÚMERO que o jogo
  manda para o Xbox, e não pelo nome: não há como cair em outra conquista. As que já estavam
  obtidas vão ao abrir o jogo, em silêncio. Sem rede ou sem conta, a conquista fica guardada e é
  tentada de novo por até 7 dias. Não dá para desfazer no Xbox: a conquista fica no perfil.
- **A presença**: enquanto o GTA VI está aberto, o perfil do Xbox diz que você está jogando.
- **Atualizar o VODKA pelos Ajustes do jogo** (linha "Emulador"): mostra a versão instalada e a
  última do GitHub oficial (`skuza-oss/vodka`). Atualizar baixa a versão portátil, confere o
  SHA-256 publicado e só então troca os arquivos do VODKA. O zip não tem nada do jogo: saves,
  configurações e o cache de shaders ficam. Com o VODKA aberto, ele recusa.

**Conquistas: Steam, repacks e Xbox casando certo**

- **O jogo do Xbox com o mesmo nome agora tem que ter as mesmas conquistas.** Antes de levar
  qualquer conquista, o Tungsten compara as listas: se menos de um terço dos nomes bate, é outro
  jogo e nada é levado. Conferido nos 500 jogos mais jogados da Steam: 268 provados iguais, e 6
  pares errados recusados (World of Tanks → a versão de console, Age of Empires II HD → a
  Definitive, War Thunder, Crossout, Assetto Corsa, Clicker Heroes).
- O nome não casa mais com a continuação ("Hollow Knight" com "Silksong", "Portal" com "Portal 2")
  nem com a "Console Edition" (Rust, RimWorld, Don't Starve Together). Nome de PC com a edição
  (GOTY, Complete, Director's Cut, "(2009)") agora acha o jogo do Xbox.
- A loja da Microsoft: dois produtos com o mesmo nome (Halo Infinite, RDR2) pegavam o que não tem
  título do Xbox; nomes com ® e ™ (Diablo IV, Titanfall 2) não eram achados.
- **Os nomes das conquistas da Steam vêm em português** (a página da Steam perdia o idioma no
  redirecionamento) e com os ícones de nome com "_" (o Portal 2 ficava sem 43 de 51).
- Sem rede há mais de 7 dias, a lista guardada continua valendo.
- Xenia, RPCS3, DuckStation e Ryujinx instalados fora do modo portátil: as conquistas e os
  troféus agora são achados. Save do Switch ilegível na abertura não solta mais todas as
  conquistas como novas.
- O aviso sem arte em 15 s não é mais jogado fora: vai sem a arte.
- A conta do Xbox que entra depois de o jogo abrir liga a presença e o vigia; a conquista ganha
  logo antes de fechar o jogo não se perde.
- Perfil: os jogos de Xbox 360 mostravam tudo trancado; conquista revogada contava como obtida;
  uma falha do RetroAchievements apagava o que estava obtido.

**A revisão de todos os módulos (78 correções)**

- **Perda de dados**: o RAR sólido podia apagar partes de outro jogo de nome parecido; INI, lista
  de fontes, ReShade.ini e conversas do WhatsApp em outra codificação (ou presos) eram lidos como
  vazios e regravados vazios; o save da nuvem do Xbox de jogo sem nome ia para a pasta de todos;
  as conquistas do Switch podiam ser regravadas sem as antigas.
- **Travamentos e quedas**: a ficha de um jogo da Steam lia todos os manifestos de todos os discos
  na tela; o download da loja do Xbox e a presença paravam com a saída do programa auxiliar cheia;
  a party do Xbox travava ao sair; o login da Steam podia esperar para sempre; imagem de disco
  estragada, exe de DOS e manifesto de vídeo torto fechavam o Tungsten; trocar de monitor no meio
  de uma junção fechava o app.
- **Rede, disco e memória**: trailers e capturas acumulavam no cache para sempre; os Clássicos
  ficavam 24 h "sem capa" depois de um apagão de rede; o LaunchBox baixava 110 MB a cada abertura;
  métricas de quadro cresciam a cada quadro; fonte apontando para um arquivo enorme enchia a memória.
- Acentos no Windows em português: programas lidos na página 850 do console (lista de programas,
  regras do firewall, recusas da Loja) e caminhos com acento no desempacotador.
- E também: o código do Real-Debrid que nunca vencia, a senha errada do Wi-Fi que ficava gravada,
  o token do Xbox que vencia numa sessão longa e desligava a presença, a frequência do monitor
  trocada na mesma resolução, a barra de tarefas presa quando o Tungsten cai e volta em menos de
  1 s, entre outras.

## Validação

- Testes automáticos, nenhuma falha: 932 no app, e 50, 49, 10, 10 e 5 nos outros programas.
  Novos: o progresso e o aviso do mod do GTA VI, a lista em português, as versões e a extração
  segura do VODKA (caminho fora da pasta recusa e não troca nada), o casamento pelas conquistas,
  o nome sem a edição.
- Com os arquivos reais desta máquina: o progresso do GTA VI (a nº 1 obtida em 20/12/2026), o
  GTA VI entrando na Biblioteca, e o VODKA 0.8.1 instalado contra o 0.8.1 publicado.
- O Xbox consultado só para leitura: o título 7952987A tem as 55 conquistas com os mesmos números
  do mod, e elas são das que se destrancam direto (sem os moldes de eventos).
- Ainda não validado nesta versão: levar uma conquista do GTA VI à conta de verdade, a presença
  com o jogo aberto e a atualização do VODKA de ponta a ponta (não havia versão nova).
- As correções do desempacotador da DODI (`unarc_host`) e do backend do Xodus estão no código, mas
  esta versão leva os mesmos binários conferidos da anterior: entram quando forem recompilados.
