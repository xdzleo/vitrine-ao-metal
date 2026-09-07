# Interface para uso com controle

A interface usa Segoe UI, com Arial como alternativa local. O atlas continua
pré-rasterizado: não há download de fontes nem rasterização de letras durante
a navegação. O atlas passou a 4096 × 4096 (16 MiB em R8), para comportar os
tamanhos maiores; isso aumenta a memória reservada, não é uma otimização de memória.

O tema usa fundo azul muito escuro, texto claro e foco lavanda. Foco tem
preenchimento, borda e halo; seleção de filtro tem um preenchimento mais discreto.
O cabeçalho separa ações globais de filtros e busca. Biblioteca, Steam, Xbox e
Catálogo são alcançáveis pelo direcional e por LB/RB. As antigas etiquetas de
ordenação/organização sem ação foram retiradas.

Configurações agrupam Fontes, Real-Debrid, Downloads e Som. O teclado modal
consome a entrada antes da tela de origem: confirmar com MENU não fecha os
ajustes, apagar com X não favorita um jogo atrás dele e navegar não troca a seção.
A linha de símbolos permite caminhos Windows e URLs. A chave digitada é mascarada
na apresentação; isso não altera a forma de armazenamento da credencial.

B retorna da ficha à biblioteca e, na biblioteca, retorna o foco ao conteúdo,
sem encerrar o dashboard. Alt+F4 continua disponível para fechar a janela.
Na ficha, cima/baixo percorrem as conquistas; esquerda/direita escolhem ações.

## Conferência

As capturas da implementação ficam em `artifacts/ui-refresh`, ignorado pelo git.
`--ui-size 1280x720 --shot arquivo.bmp` permite conferir um tamanho específico
sem alterar o monitor. O parâmetro só se aplica a capturas; o modo normal
continua sendo a tela inteira do monitor.

A fila usada nas capturas de downloads é sintética (`--fila-falsa`); as capturas
não demonstram uma transferência real. A biblioteca mostrada vem dos jogos
Steam detectados nesta máquina.

Referências consultadas:

- [Xbox XAG 101: exibição de texto](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/101).
  Orientação para legibilidade à distância; não alegamos conformidade integral
  ou certificação de acessibilidade.
- [Microsoft: sincronizar GDI antes de acessar os pixels](https://devblogs.microsoft.com/oldnewthing/20100923-00/?p=12773).
  A geração do atlas agora finaliza o lote GDI antes de copiar o DIB para a CPU.
