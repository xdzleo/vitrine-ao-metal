# Vitrine 1.8.4 — Capas dos Clássicos

A biblioteca resolve capas de Xbox 360 pelo identificador do jogo instalado e
busca a arte no XboxUnity, mantendo a frente da caixa e o logotipo. Aceita XEX,
ISO XGD2/XGD3 e GOD. PS3 usa a arte local; todas as cinco plataformas aceitam
imagens junto do arquivo do jogo.

- Atualizar Clássicos traz capas novas sem reiniciar e preserva favoritos e
  histórico ao substituir uma imagem.
- Proporção preservada, sem esticar ícones ou cortar títulos.
- Cache BC7 e renderização DX12/DirectStorage existentes; preparação em segundo
  plano e reaproveitamento na próxima abertura.
- Mantém o redesenho de Configurações da 1.8.3 e os botões Xbox/PlayStation.
- Corrige LB/RB e abertura em uma aba específica: os jogos exibidos passam a
  acompanhar o filtro destacado imediatamente, inclusive em Clássicos.

Instale **Vitrine-1.8.4-Setup.exe**. O pacote Dashboard serve ao atualizador
integrado, com supervisor 1.8.0 ou posterior. Releases anteriores preservadas.

275 testes Rust aprovados. Validação de importação, atualização, navegação e
renderização exclusivamente oculta em 4K, usando arquivos sintéticos e uma capa
real do XboxUnity. Não foram iniciados jogos ou emuladores na tela do usuário.

PS1/PS2/Switch dependem de imagens locais; não há busca online por nome nessas
plataformas. A transferência Premium real continua dependendo de uma chave
Real-Debrid válida. Controle físico → monitor continua sem teste físico.

[Como as capas funcionam](CLASSICS-ART.md) · [Pendências](PENDENCIAS-CONSOLE.md)
