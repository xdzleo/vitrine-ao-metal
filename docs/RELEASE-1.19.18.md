# Tungsten 1.19.18 — a arte dos jogos novos, as capas sem deformar e o download que não se perde

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**A arte dos jogos novos da Steam**

- A Steam passou a guardar a arte dos jogos novos num endereço com um código no meio, e o
  endereço de sempre responde "não existe". O Phantom Blade Zero (e todo lançamento recente)
  ficava sem a tela cheia do LB/RB, sem o fundo do PS5ish, sem a arte do topo do Início e da
  ficha, e com as iniciais no lugar da capa no celular. Agora, quando todos os endereços de sempre
  dizem "não existe", o Tungsten pergunta à loja onde está a arte e baixa de lá. Os de sempre
  continuam primeiro: nos jogos que os têm nada muda, e o PS5ish segue igual ao Playnite.
- **A marca de "este jogo não tem arte" vence em 7 dias.** Antes valia para sempre: o jogo visto
  antes de a Steam ter a arte ficava sem ela de vez. As marcas antigas não valem mais, e esses
  jogos são buscados de novo, sozinhos.
- O logotipo dos jogos novos continua sem: a Steam não diz em nenhum endereço público onde ele
  fica. O PS5ish escreve o nome do jogo no lugar, como o Playnite.

**Capas e catálogo**

- **As capas do Xbox não saem mais achatadas.** A arte da conta Xbox é quadrada e era espremida 7%
  na vertical (a quase quadrada, até 26%). Agora corta um pouco em cima e embaixo, sem deformar.
  As capas da Microsoft que já estão no disco são refeitas uma vez, sozinhas, na próxima
  sincronização, e aparecem certas na abertura seguinte.
- **O catálogo não lê mais uns 30 GB do disco para saber quais capas já tem.** Ele lia cada
  arquivo inteiro, numa conferência que se repetia a cada 25 capas achadas na loja e segurava a
  fila das fontes (adicionar fonte e as capas pedidas pela tela esperavam). Agora olha só o
  tamanho: meio segundo para 76 mil capas. Endereço repetido na lista é baixado uma vez só.
- **A capa quadrada do PS5ish não some mais por 14 dias depois de uma queda de internet**: só a
  resposta da loja marca o jogo como "sem capa".
- **A marca de "sem capa" vencida se renova.** No Windows, gravar o arquivo vazio de novo não
  mudava a data dele, e os Clássicos voltavam a pedir todas as capas que faltam a cada passada,
  com 350 ms de espera entre uma e outra.
- **A grade não trava ao refazer a lista** (catálogo atualizado, download que começa ou termina,
  sincronização do Xbox): ordenar 100 mil nomes caiu de 692 ms para 69 ms, na mesma ordem.
- **O preço vencido some da tela.** A promoção que acabou seguia mostrando "-50%", e sem internet
  ficava assim para sempre. Volta quando a loja responder.
- A abertura lista a pasta de capas uma vez, e não três, antes do primeiro quadro.

**Download e instalação**

- **Trocar a pasta de downloads não esconde mais os jogos de antes.** Depois de um C: → D: no chip
  de unidade, os jogos baixados na pasta antiga sumiam da biblioteca e dos Clássicos, e os
  repacks esperando instalar eram esquecidos (os arquivos continuavam no disco). Agora o Tungsten
  lembra as pastas antigas e procura nelas também.
- **O link HTTP comum mostra a porcentagem**, o "X de Y" e o "faltam". E, ao retomar, confere se o
  arquivo do outro lado ainda é o mesmo: se mudou, recomeça do zero, em vez de emendar dois
  arquivos diferentes.
- **Um download inteiro não vira mais a página de erro do servidor.** Acontecia quando o antivírus
  segurava a renomeação de um arquivo de tamanho múltiplo de 8 MiB (um volume `.7z.001` de
  1000 MB, por exemplo).
- **O RAR sólido mostra a porcentagem da extração.** Ficava em 0% até o fim, e a frase dizia que o
  arquivo encolhia, o que não acontece nesse caso.
- **O `.7z` cortado diz "arquivo danificado"**, e o A baixa de novo, no lugar de um erro em inglês
  com "A tenta de novo", que nunca resolvia. Método de compressão não suportado continua sem pedir
  para baixar de novo.
- **Reabrir o Tungsten com um instalador ainda rodando**: a linha volta como "instalando", espera
  ele terminar, usa o resultado dele e depois instala o runtime que faltar. Antes a instalação
  sumia da tela, e o A abria um segundo instalador do mesmo jogo.
- **O instalador aberto na tela espera a vez.** Com outro instalando junto, ele podia registrar o
  jogo na pasta do outro.
- **Dois repacks do mesmo jogo instalando juntos** vão para "Jogo" e "Jogo (2)", e não mais para a
  mesma pasta.
- A instalação começada pela própria abertura não aparece mais como "não terminou".

## Validação

- Testes automáticos, nenhuma falha: 840 no app, e 49, 10, 47, 6 e 5 nos outros programas.
- Phantom Blade Zero com a Steam de verdade, pelo código do app, a partir das marcas antigas
  gravadas em 16/12: a arte da tela cheia (3840×1240), o fundo do PS5ish (1438×810), a arte da
  ficha guardada, e o celular levado à capa da loja.
- Os casos de rede dos downloads e das capas, contra servidores locais; o instalador que continuou
  rodando, com um processo de verdade; os formatos de verdade do HatchZip (RAR4 e RAR5 sólidos,
  `.7z` cortado).
- Instalada neste PC pelo Setup publicado, por cima da 1.19.17: o `vitrine.exe` instalado é o
  mesmo do pacote.
- Ainda não validado nesta versão: as telas abertas no app instalado (a arte do Phantom Blade foi
  conferida pelos testes, não vista na tela); a porcentagem andando numa extração grande de RAR
  sólido (os arquivos de teste são pequenos demais); e o MSI que continuou rodando depois de
  reabrir o Tungsten: ele não grava registro, e aparece como "não terminou", como antes.
