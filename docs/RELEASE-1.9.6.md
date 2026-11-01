# Vitrine 1.9.6 — Grade fluida, capas bonitas e ficha sem atraso

A grade do catálogo desce como a de um console, as capas que a Steam gerava com
borrão viraram capas de verdade e a ficha do jogo abre já com o jogo certo.

**Descer na grade**

- O foco fica no meio e a grade anda por baixo dele, com uma mola que guarda o embalo:
  segurando o direcional, as fileiras deslizam em vez de dar trancos. A repetição começa
  devagar e acelera, no controle, no teclado e na roda do mouse (que antes parava depois
  de uma fileira).
- As fileiras somem suaves sob o cabeçalho e o rodapé, recuam um pouco ao sair, e a capa
  que chega do disco aparece em 160 ms em vez de surgir de repente.
- O disco saiu do quadro: as capas são lidas por uma thread própria, na ordem da pressa
  (a tela, depois para onde a grade anda). Pior quadro rolando: de 38,7 ms para 5,8 ms
  (o que sobra é a montagem do catálogo, uma vez, na abertura).
- O fundo virou uma passada só no shader, no lugar de cinco camadas de tela inteira. Em
  4K a placa pinta 3,6 telas de pixels por quadro em vez de 6,1, e gasta 0,10 ms.
- Memória: as capas ocupam 100 MB na placa (antes ~400 MB) e o processo, ~510 MB de
  memória privada (antes ~916 MB).

**Capas**

- Jogo antigo na Steam não tem capa em retrato, e a loja gera uma com a arte numa faixa
  e borrão de listras em cima e embaixo. A Vitrine reconhece essas capas e as recompõe:
  a arte ampliada e desfocada de fundo, com a luz dela, e a arte nítida por cima com
  reflexo. As do disco são refeitas uma vez, ao fundo, e trocam na tela se dissolvendo.
  Conferido nas 5.358 capas do cache: 111 refeitas, nenhuma capa de verdade tocada.
- Arte horizontal (quando a loja não tem retrato) não é mais esticada para retrato.
- Mais capas encontradas: busca na loja da Steam pelo nome quando a lista de apps não
  acha o jogo, e o endereço real da arte quando o fixo responde 404. No catálogo de
  teste, 86% dos jogos com capa (antes 63%).

**Ficha do jogo**

- Abria mostrando partes do jogo anterior: a arte de fundo no primeiro quadro, o botão
  "Sincronizar Xbox" com as conquistas do outro, e, quando o catálogo se atualizava ao
  fundo, até outro jogo inteiro. Corrigido.
- O pedido do jogo novo esperava o download da arte do anterior; não espera mais. Com o
  foco parado um instante num jogo da grade, a ficha dele já é buscada, e abre pronta.
- Visual novo: a capa como pôster nítido quando não há arte horizontal (antes esticada),
  a arte horizontal entrando com zoom que assenta, esqueleto no lugar do "Buscando…", e
  os botões presos no lugar enquanto a informação chega.

**O que não foi conferido**

- As medições são do modo de teste, sem janela. No controle, na tela de verdade, quem
  confere é a pessoa.
- Capas antigas que foram esticadas a partir da arte horizontal não se distinguem no
  disco; só se corrigem se forem baixadas de novo.
- A ficha pronta ao abrir depois de parar o foco num jogo não foi testada no controle.

Instale **Vitrine-1.9.6-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior. Releases anteriores preservadas.
