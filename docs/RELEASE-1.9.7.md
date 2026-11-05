# Vitrine 1.9.7 — Ficha instantânea e jogos que abrem

Todo jogo do catálogo já tem ficha no disco antes de ser aberto, a ficha abre no quadro
do clique, e a Vitrine abre o executável certo do jogo instalado.

**Ficha sempre pronta**

- Ao abrir, a Vitrine pede à loja da Steam as fichas do catálogo em lote, 150 jogos por
  pedido: descrição em português, estúdio, lançamento, gêneros, avaliações e controle.
  Medido num catálogo de 5.344 jogos: 5.329 fichas no disco em 90 segundos. Jogo novo
  de uma fonte nova entra no próximo lote.
- Conquistas e Metacritic, que só a página de cada jogo traz, são completados ao fundo,
  um jogo a cada 1,2 s, começando pelos que estão na tela.
- As fichas do disco vão para a memória ao abrir. Medido no quadro do clique, com o foco
  antes no jogo: informação em 0,02 ms, quadro inteiro em 0,03 ms, os ícones das
  conquistas e a arte grande já na placa.
- A arte grande e os ícones vêm pela thread de leitura, como as capas: o disco saiu do
  quadro do clique (só a arte custava 1,4 ms ali).
- A fila de fichas não espera mais a rede do jogo anterior: o download de um jogo por
  onde o foco passou é cancelado quando outro é pedido.

**Jogos instalados**

- O executável do jogo era "o mais raso primeiro", e o Dragon Ball FighterZ abria o
  instalador do EasyAntiCheat. Agora o `-Shipping.exe` da Unreal ganha, depois o maior;
  anti-cheat, cracks alternativos (`NoDVD`) e ferramentas do motor ficam de fora. Jogo
  já instalado com o alvo errado é corrigido sozinho ao abrir a Vitrine.
- O jogo começa na pasta dele, e não na da Vitrine.
- Jogo que fecha ao abrir mostra o nome e o código de saída, em vez de "o launcher foi
  fechado".

**Ficha do jogo**

- A capa sai voando da grade e pousa no pôster, como no PS5.
- Abas de vidro com a lente deslizando entre "Visão geral" e "Conquistas"; o conteúdo
  troca deslizando para o lado da aba nova.
- Conquistas em cartões de vidro, cinco colunas e duas fileiras: cabem dez de uma vez.
- O vetor de ícones de conquista enchia e parava de aceitar, ou crescia apagando tudo e
  deixando ícones trocados. Agora tem 512 vagas com rodízio.

**O que não foi conferido**

- O Dragon Ball FighterZ da FitGirl abre o executável certo, mas o próprio jogo fecha em
  1 s: a peça da CODEX que substitui o Denuvo não roda no Windows 11 Insider desta
  máquina. Não é da Vitrine.
- A transição da capa voando não foi capturada no meio, só conferida no código.
- Os cerca de 860 jogos do catálogo que a Steam não reconhece não têm ficha.

Instale **Vitrine-1.9.7-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior. Releases anteriores preservadas.
