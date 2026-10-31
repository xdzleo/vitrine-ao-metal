# Vitrine 1.9.3 — Biblioteca de console e metade da memória

Sair da Home para a Biblioteca ou o Catálogo não troca mais de aparelho. E a
Vitrine passa a ocupar metade da memória.

**Biblioteca e Catálogo**

- A mesma moldura da Home: marca, Downloads com contador, Ajustes e a conta
  com o relógio no alto; a barra de abas de vidro (Biblioteca, Steam, Xbox,
  Catálogo, Clássicos) com ícones e a lente que desliza.
- O jogo em foco aparece grande acima da grade, com origem, horas,
  conquistas e favorito.
- Grade de capas sem texto embaixo, oito colunas em qualquer tela 16:9. Um
  anel de foco anda de capa em capa e a capa em foco cresce. Ao trocar de aba
  ou filtro, as capas entram em cascata, do lado para onde a aba andou.
- Jogo sem arte ganha capa provisória com o ícone da origem e o nome.
- O Catálogo diz "Preparando o catálogo" enquanto lê as fontes, em vez de
  dizer que está vazio.
- Controle: barra do alto, abas, filtros e busca, grade — de cima para baixo.
  Esquerda e direita ficam dentro da fileira.

**Downloads**

- A fila em vidro: lente que desliza, estado numa pílula colorida, barra de
  progresso com brilho e a pasta com o espaço livre numa cápsula.
- A entrada do Real-Debrid com o código bem grande.

**Memória e resposta** (4K, 1.000 capas)

- 260 MB → 133 MB residentes. O DirectStorage não liga mais a descompressão
  pela placa quando o cache é cru (custava ~95 MB à toa) e é solto depois da
  abertura; as cópias do atlas de fontes saem da RAM depois de subirem.
- CPU por quadro rolando a grade: mediana 0,125 → 0,099 ms. As capas
  continuam carregando no mesmo tempo (~84 ms).

Instale **Vitrine-1.9.3-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior. Releases anteriores preservadas.

[Biblioteca de console](BIBLIOTECA-CONSOLE.md) · [Movimento e vidro](MOTION-GLASS.md)
