# Vitrine 1.8.1 — Launcher dentro da experiência de console

- Janela original do launcher sobre um painel DX12 da Vitrine, com nome do jogo,
  instruções do controle e contagem regressiva. Analógico move o mouse; A/cruz clica.
- Opções e diálogos continuam usando seus botões originais.
- Se nenhum jogo for identificado em 15 segundos, o launcher daquela tentativa
  é encerrado e a Home retorna. O fechamento aguarda até 4 segundos por resposta.
- Ao detectar o jogo, a tradução para mouse e a contagem terminam. Uma transição
  que aconteça durante o fechamento também é preservada.
- Shadow of the Tomb Raider: launcher e opções deixam de ser confundidos com
  gameplay, mesmo usando o mesmo executável/PID. Perfis locais são compartilhados
  pela navegação e pela detecção de sessão.
- A UI aguarda eventos dos serviços e prazos reais, substituindo a consulta geral
  a cada 50 ms. Relógio, supervisão e notificações mantêm seus próprios prazos.
- Testes de renderização podem rodar ocultos em 4K, sem tomar foco ou ler o controle.
- Removida uma pré-leitura de capas que alocava memória e descartava os dados antes
  do carregamento efetivo. O caminho BC7/DirectStorage permanece disponível.

## Instalação

Use **Vitrine-1.8.1-Setup.exe**. O instalador mantém Program Files, atalhos,
Registro e documentação. O ZIP Dashboard é para o atualizador integrado;
requer o supervisor 1.8.0 ou posterior.

## Validação e limites

250 testes Rust aprovados. Os testes de integração usam janelas e jogos
locais descartáveis, passando pelos mesmos comandos consumidos do controle.
Não equivalem a certificar todos os launchers ou medir USB → pixel.

A janela externa é posicionada sobre o painel; mantém processo, DPI e tamanho
próprios. Não há captura/transmissão de vídeo por quadro, reparenting nem injeção
em jogos. A inspeção real do SOTTR identificou seu launcher e diálogo de opções;
a transição para jogo foi reproduzida em fixture com as mesmas classes de janela.

[Uso do assistente](ASSISTENTE.md) · [Roadmap do console](HYPER-CONSOLE.md).

## Bancada desta versão

- Fechamento de launcher sem jogo: 15,562 s desde a criação do processo de teste,
  incluindo a abertura inicial da Vitrine. Handoff para jogo durante WM_CLOSE preservado.
- Fixture com classes do SOTTR: mouse, opções, Play no mesmo PID, jogo vivo além
  do prazo, Guide/retomada e retorno ao encerrar o jogo.
- Assistente manual: Invoke, checkbox, teclado Unicode, senha sem leitura,
  diálogo, mouse e bloqueio de cliques fora da janela/perda de foco.
- Após o pedido de testes minimizados, as verificações passaram a ser ocultas.
  Home, biblioteca, ajustes e 5.000 entradas foram renderizados em 3840×2160;
  a sonda confirmou ausência de janela visível e de aquisição de foco.
- Com cache aquecido, em 8 s: Home 0,20% de um núcleo, 5 quadros e 6 retornos de
  espera; biblioteca supervisionada 0,39%, 4 quadros e 12 retornos. O renderer
  entregou 8 pulsos, com intervalo máximo de 1.000 ms.
- A primeira abertura sem capas consumiu 19,72% de um núcleo durante download e
  processamento inicial. É uma carga diferente de repouso com cache pronto.

As medições ocultas não incluem Present/VSync e não são uma comparação de FPS
com a 1.8.0. O teste final de cliques físicos não foi reaberto na área de trabalho.
