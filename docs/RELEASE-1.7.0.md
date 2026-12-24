# Vitrine 1.7.0 — Home e controles do console

- Home como entrada padrão, com jogos instalados e acesso pelo controle à biblioteca,
  catálogo, downloads, assistente de aplicativos, configurações e energia.
- PS/Xbox abre o menu rápido; retome o jogo, volte à Home ou feche a sessão com confirmação.
- Volume e mudo da saída padrão via Core Audio, também acessíveis por Configurações → Som.
- Desligar, reiniciar e encerrar Vitrine com confirmação que começa em Cancelar.
- Telas desenhadas em DX12, com os atlas BC7 e ícones coloridos existentes, incluindo 4K.
- Bancada corrigida: a opção de 5.000 jogos anteriormente mantinha 51 instalações
  nesta máquina. A nova medição registra a quantidade real de títulos usada.

Validação: 214 testes Rust, navegação/capturas nativas em 720p e 4K,
retorno/retomada/troca/fechamento com jogos de teste e leitura/setters reais de
áudio HDMI. Ações de desligar/reiniciar foram verificadas em modo simulado.
Na carga sintética corrigida de 5.000 entradas com 49 capas reutilizadas,
processamento por quadro: mediana 0,172 ms e p95 0,253 ms; não é medida de
latência física do controle até a tela.

Boot sem Explorer, captura/gravação, gerenciamento completo de rede/display e
recuperação automática da sessão após crash ainda estão pendentes. A recuperação
e o instalador da Vitrine continuam disponíveis.

Detalhes de funcionamento, limites e validação: [CONSOLE-MENU.md](CONSOLE-MENU.md).
