# Tungsten 1.19.11 — o painel não fecha mais na abertura por causa de um jogo com tradução em árabe

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.
> Quem está preso na tela "Abertura interrompida" da 1.19.10 precisa instalar pelo Setup:
> o painel não abre para chegar ao menu de atualização.

**Correção: "Abertura interrompida" em toda abertura**

Na 1.19.10 o painel fechava uns 2 segundos depois de abrir, sempre, e depois de duas novas
tentativas o Tungsten mostrava a tela de recuperação. O "Modo de compatibilidade" não resolvia,
porque o problema não era o vídeo.

A causa: ao varrer as pastas de download, o Tungsten olha cada nome de arquivo à procura do
Title ID de atualização/DLC de Switch. Essa busca cortava o nome em pedaços de 16 bytes, e num
nome com letras de mais de um byte o corte caía no meio de uma letra e o painel era encerrado.
O arquivo que disparou isso foi a tradução árabe de um jogo Unity
(`localization-string-tables-arabic-العربية_assets_all.bundle`, do DRIVE Rally), mas qualquer
jogo baixado com um arquivo assim fazia o mesmo. A busca agora compara bytes e nunca corta letra.

**Outras quedas do mesmo tipo**

Uma varredura atrás de cortes de texto parecidos achou e consertou mais quatro, que derrubavam
o painel em situações mais raras: a página de conquistas da comunidade Steam (corte em 4000
bytes), a capa de um clássico com código curto, uma pasta de saves com nome acentuado e um port
do Recomp com a lista de preparo vazia. Agora, se algo ainda derrubar o painel, o motivo fica
escrito em `%LOCALAPPDATA%\Vitrine\panico.log` (versão, thread e linha), para o próximo
conserto não depender de adivinhar.

**Navegação pelo controle**

- A ficha não troca mais de jogo sozinha. Quando a Steam, a Loja do Windows, os Clássicos ou os
  ports chegavam depois da abertura e um jogo novo entrava antes do focado, o foco e a ficha
  aberta pulavam para o vizinho: o Jogar abria outro jogo, e o Apagar armado apagava outro jogo
  no segundo toque. Agora o foco segue o jogo; se o jogo da ficha sai da lista, a ficha fecha.
- Botões apertados juntos não se perdem nem trocam de ordem. Dois A rápidos no teclado da tela
  digitam duas letras, e A seguido de → confirma onde o A foi apertado.
- B nas Configurações e nos Downloads abertos pelo Início volta ao Início, na aba de onde você
  saiu, e não à Biblioteca.
- Energia aberta pelo Início: o B volta ao Início (antes ia ao menu rápido, e mais um B levava
  à Biblioteca). O "não" e o B de uma confirmação voltam com a mesma opção em foco.
- Depois de confirmar Fechar jogo ou Desligar, o B sempre sai da confirmação. Antes, se a
  resposta não viesse, o menu engolia todos os botões.

**Celular nas Configurações**

- Configurações > Celular mostra o endereço (IP e porta) e o código o tempo todo. Antes o
  endereço aparecia uma vez na barra de status e a próxima mensagem apagava.
- Liga/desliga: desligar fecha a porta na hora e fica salvo nas preferências.

## Validação

- O nome real do arquivo virou teste, e outro teste varre uma pasta de jogo Unity com ele, como a
  thread de downloads faz. Com o código da 1.19.10 os dois quebram na mesma linha do erro do PC
  (`emulators.rs:531`); com a correção passam.
- O `vitrine.exe` novo foi aberto com os dados reais do PC onde a 1.19.10 fechava em toda
  abertura, com o DRIVE Rally na pasta de downloads.
- Um teste de fuzz passa 12,6 milhões de textos aleatórios (acentos, árabe, emoji, marcadores)
  por 63 funções de texto. Com a busca antiga ele acha o erro da 1.19.10 sozinho.
- Um teste "macaco do controle" aperta botões ao acaso em 20 milhões de passos, passando pelo
  Início, Biblioteca, ficha, Downloads, Configurações e teclado da tela, com a lista de jogos
  mudando por baixo. Depois de cada aperto ele confere que nenhum foco aponta para fora da lista
  e que o B sempre leva de volta ao Início. Foi ele que achou o B da Energia.

## Limites conhecidos

- Os mesmos da 1.19.10.
