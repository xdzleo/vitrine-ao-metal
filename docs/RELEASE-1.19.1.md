# Tungsten 1.19.1 — atalhos dos jogos na Steam e na área de trabalho, e o Ocarina na biblioteca

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Atalhos dos jogos instalados**

- Todo jogo instalado que abre por um executável (baixados pelo Tungsten, repacks, ports do
  Recomp) ganha um atalho na biblioteca da Steam e outro na área de trabalho, uma vez por jogo.
- Na Steam, o atalho leva o nome do jogo e as artes: capa em pé, capa deitada, arte de fundo,
  logo e ícone. Elas vêm, nesta ordem, da loja da Steam (pelo número do jogo ou pelo nome), da
  base pública do LaunchBox (fundo, logo e banner, também de jogos que não estão na Steam) e, por
  fim, são montadas a partir da capa. O arquivo de posição do logo é gravado como o Steam ROM
  Manager faz: sem ele a Steam deixa o logo de um atalho em branco.
- Atalhos criados antes ganham as artes novas uma vez (a Steam reabre de novo).
- A Steam só lê esses atalhos ao abrir: o Tungsten a fecha do jeito normal, grava e a reabre em
  segundo plano. Com um jogo aberto, espera.
- Apagou um atalho? Ele não volta. A lista do que já foi criado fica em `atalhos.txt`, ao lado das
  preferências; tirar uma linha de lá cria de novo.
- Os atalhos que já existiam na Steam ficam, e uma cópia do arquivo original é guardada antes da
  primeira mudança (`shortcuts.vdf.antes-do-tungsten`).

**Ports do Recomp na biblioteca**

- O port aparecia só com o nome dele e sem capa: o Hookshot entrava como "Hookshot", e buscar
  "ocarina" não achava. Agora é "The Legend of Zelda: Ocarina of Time (Hookshot)", com a capa do
  catálogo. O tempo de jogo que já havia continua.

**Limites conhecidos**

- Atalho de jogo de fora da Steam não tem descrição, notícias nem conquistas na página dele: isso
  vem da loja e só existe para jogos da sua conta.
- Jogos da conta Xbox não ganham atalho: eles só abrem pela ponte do Tungsten.
- Nesta máquina os 7 jogos ficaram com fundo, capa deitada e capa em pé, e 6 com logo. A arte do
  LaunchBox é a que a base tem: algumas são enviadas por fãs e podem destoar.
- A primeira vez baixa de novo a base do LaunchBox (~110 MB), para guardar também fundo, logo e banner.
- O SteamGridDB, que o Steam ROM Manager usa, pede uma chave de conta: ainda não está no Tungsten.
