# Vitrine 1.8.3 — Configurações de console

Configurações redesenhadas para TV e controle: nove categorias em navegação
lateral, ícones consistentes, tipografia legível, estados claros e foco destacado.
As telas internas do sistema, Clássicos e teclado acompanham o novo acabamento.

- Cima/baixo seguem a coluna visível; A/direita entram nas opções, sem executar
  uma ação acidentalmente. B/esquerda voltam às categorias.
- Alternadores para som e assistente; seleção única para Xbox/PlayStation/Auto.
- Imagens coloridas originais dos botões preservadas.
- Textos longos ficam dentro dos painéis; informações da conta e validade de
  sessão continuam disponíveis, sem inventar prazo de expiração.
- DX12 nativo, mesmo atlas de texto e desenho por instâncias. Sem efeitos
  contínuos. Confirmar ajustes não refiltra mais a biblioteca atrás do menu.

Instale **Vitrine-1.8.3-Setup.exe**. O pacote Dashboard é para o atualizador
integrado, com supervisor 1.8.0 ou posterior. Mantém torrent, Real-Debrid,
Clássicos, DirectStorage e demais recursos da 1.8.2.

265 testes Rust aprovados. Montagem da tela em 4K: medianas de 0,0137 a
0,0157 ms de CPU (não é latência controle → monitor).

Validação visual e de controle com o aplicativo inteiramente oculto, em 4K;
testes de limites também em 720p e 1080p. Operações Premium reais dependem de
chave Real-Debrid válida; controle físico → monitor requer teste físico.
As capas automáticas de ROMs continuam como trabalho separado.

[Detalhes e testes](SETTINGS-CONSOLE.md) · [Pendências](PENDENCIAS-CONSOLE.md)
