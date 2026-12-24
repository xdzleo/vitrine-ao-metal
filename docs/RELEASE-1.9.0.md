# Vitrine 1.9.0 — Vidro e movimento

As telas de sistema ganham estrutura de console com acabamento de vidro
líquido: lâminas translúcidas sobre luz colorida, cápsulas, e o foco como uma
lente que desliza por cima das opções. Tudo continua numa única chamada de
desenho DX12, sem passo de desfoque.

- Configurações, Configurações do console, Home, menu rápido, energia,
  desempenho e teclado na tela redesenhados no mesmo material.
- Movimento que não atrasa a entrada: o estado muda no quadro do toque, o
  primeiro quadro já é o maior passo, e tudo encaixa e devolve o laço ao
  repouso. Nenhuma animação ociosa.
- Cada categoria tem sua cor, que atravessa o fundo junto com o foco.
  Conteúdo entra escalonado, alternadores deslizam, confirmar afunda o botão.
- Biblioteca com rolagem suave e cartão em foco que acende e se ergue; listas
  do sistema e menu rápido rolam de verdade, recortadas.
- Novo ícone do aplicativo e nova marca do cabeçalho, em vidro.
- Ícones Fluent na Home, menu rápido, energia e cabeçalho da biblioteca.
- Respeita "Mostrar animações" do Windows.

Instale **Vitrine-1.9.0-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior. Releases anteriores preservadas.

Montagem das configurações em 4K: 13,7 a 15,6 µs em repouso, como na 1.8.4;
passo do movimento 0,1 µs. Amostras de CPU locais, não latência física.

Limites: o vidro é simulado (sem refração real). Controle físico → monitor e
a medição de repouso em janela real não foram refeitos nesta versão.

[Movimento e vidro](MOTION-GLASS.md) · [Pendências](PENDENCIAS-CONSOLE.md)
