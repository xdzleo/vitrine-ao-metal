# Tungsten 1.17.0 — saves do Xbox que funcionam e mostram o que estão fazendo

Os saves do Xbox estavam quebrados nos Ajustes do jogo: o save da conta não aparecia para
vários jogos, e quem baixava não via nada acontecendo. Esta versão corrige isso.

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Saves do Xbox**

- O par do Xbox é achado para mais jogos: a versão da Steam, o repack e a versão da conta
  com outro sobrenome (edição ou plataforma) agora casam. "Hollow Knight" acha "Hollow Knight:
  Voidheart Edition"; "Hollow Knight: Silksong" continua sendo outro jogo.
- Jogo baixado pela loja só casa pelo produto e pelo título do pacote. Antes, um jogo podia
  mostrar (e enviar) o save de outro com nome parecido.
- Os Ajustes dizem por que o Xbox não aparece: sem save na nuvem, só conquistas na conta, jogo
  ainda sem save neste PC, formato diferente, login expirado ou sem conta.
- Code Vein passa a casar o save do Xbox, que grava o slot com o nome do arquivo do PC.
- Cada ficha consulta a nuvem em segundo plano e responde na hora com o que está no PC. A
  consulta de uma ficha que você fechou é cancelada, e ela não trava as outras.
- Quando a nuvem não mudou, a ficha não baixa o save de novo: uma listagem confere e o save
  em disco é usado. Gears of War passou de 97 s para cerca de 3 s por ficha.
- Quando a nuvem mudou, só os contêineres alterados são baixados.
- Barra de progresso na linha "Baixando o save do Xbox…", com a porcentagem e os MB.

**Aplicar o save**

- Escolher o save do Xbox e apertar Jogar copia os arquivos para o PC, com backup do que
  havia em `%LOCALAPPDATA%\Vitrine\saves-backup`. Saves que só existem no Xbox viram pastas
  novas ao lado das do PC.

**Limites conhecidos**

- A barra aparece na ficha, enquanto a nuvem é consultada. Ao apertar Jogar, o envio do save
  segue só com o texto de status, sem barra.
- Saves do Xbox com arquivo maior que 4 MB não são enviados de volta para a nuvem; o erro agora
  diz isso por extenso.
- Aplicar e enviar foram conferidos com cópias das pastas e com o Cuphead reenviado sem mudar;
  não com um jogo aberto em seguida, nem com um save novo subindo para o Xbox.
- Jogo baixado pela loja: o save da conta foi conferido na ficha, mas não aplicado.
- Mouse e controle físicos não foram testados nesta rodada.
