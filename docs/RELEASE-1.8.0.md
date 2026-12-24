# Vitrine 1.8.0 — Sistema, captura e recuperação de sessão

- Histórico de execução e tempo jogado persistentes; Home prioriza jogos recentes.
- O painel recupera a sessão depois de reiniciar, verificando PID, criação e
  executável do jogo. A biblioteca continua mostrando somente instalações.
- Sistema pelo controle: resolução/frequência com confirmação e reversão em
  15 segundos, Wi-Fi com teclado na tela, destino de downloads e saída de áudio.
- Modo console por conta, opcional após instalar pelo Setup, com restauração
  da interface anterior. Não habilita login automático nem muda segurança/UAC.
- Menu rápido com captura PNG, gravação H.264/AAC da janela e áudio do jogo,
  além de CPU/RAM dos processos da sessão.
- Atualizações do painel em versões separadas, pacote e arquivos verificados,
  chave GitHub protegida por DPAPI, reversão automática de primeira abertura e
  restauração manual pelo Recovery. Supervisor instalado permanece preservado.
- Setup em Program Files, atalhos, Registro, runtime de mídia e documentação.
  A desinstalação impede remover a interface ainda usada como shell por uma conta.

## Instalação

Execute **Vitrine-1.8.0-Setup.exe**. A primeira instalação deste mecanismo de
atualização precisa do Setup: o supervisor 1.7.0 não entende versões adicionais.
O ZIP Dashboard é um pacote para o atualizador, não um aplicativo portátil.

Requisitos desta build: Windows x64, CPU x86-64-v3/AVX2 e GPU compatível com DX12.
Gravação com áudio por processo exige Windows build 20348 ou posterior.

## Validação e limites

240 testes Rust. Testes de processos cobrem crash, travamento, recuperação de
sessão, troca/fechamento de jogos de teste, captura com áudio e reversão de versão.
Os menus foram inspecionados em 4K e percorridos pelos mesmos comandos de navegação
usados pelo controle. Isso não mede a latência física USB → monitor.

Gravação validada com NVENC em SDR. AMF/QSV, HDR, sessões longas e sincronização
audiovisual precisa precisam de bancada adicional. Wi-Fi real, mudança para outro
modo físico de vídeo, troca entre duas saídas de áudio e login com CustomShell
não foram exercitados nesta máquina. O shell real do usuário foi preservado.

Ainda faltam galeria por controle, pareamento, perfis por jogo, gestão completa
de armazenamento, provisionamento de conta/login e suspensão de jogos compatíveis.
Esta versão não representa o encerramento do roadmap HYPER CONSOLE.

Detalhes: [Sistema e sessão](SISTEMA-CONSOLE.md), [Atualizações](ATUALIZACOES.md)
e [Roadmap do console](HYPER-CONSOLE.md).
