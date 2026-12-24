# Tungsten 1.19.7 — jogar na TV enquanto outra pessoa usa o monitor, Downloads com palco e login do Xbox atrás de VPN

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Jogo da TV sem foco (duas telas, duas pessoas)**

Com a opção "Jogo da TV sem foco" ligada em Ajustes e duas telas:

- O mouse de quem está no monitor não entra mais na TV: ele desliza pela borda. Antes passava
  nos instantes de troca de janela.
- Janela de outro programa que abre na TV vai sozinha para o monitor.
- A tecla Windows abre o Iniciar no monitor, e não em cima do jogo.
- A barra de tarefas da TV fica escondida enquanto o jogo cobre a tela. Ela piscava por cima do
  jogo a cada toque na tecla Windows (16 vezes em 40 toques, medido com o Lies of P; agora 0).
  Volta quando o jogo fecha ou é minimizado.
- O controle da TV não mexe mais no monitor. O Windows transformava o analógico e os botões em
  teclas de navegação e as entregava à janela com o foco, que era a de quem estava no monitor.
- O menu rápido abre por cima do jogo sem tirar o foco de quem está no monitor, e sem o jogo
  piscar. O botão do menu deixou de falhar com o foco no monitor: durante o jogo o Tungsten
  entra no modo de economia do Windows e perdia a maior parte dos apertos.
- O EasyFPS e os avisos de conquista aparecem na tela do jogo, e não na do foco.
- Mais jogos continuam lendo o controle sem o foco (os que usam DirectInput).

**Downloads**

- A tela nova tem dois lados: à esquerda o download em foco, grande, com a capa, a porcentagem,
  a velocidade, o tempo e o tamanho; à direita a fila, compacta.
- No alto, quantos estão em andamento, na fila, prontos e com aviso, e a pasta com o espaço livre.
- Repack que o Real-Debrid entrega num RAR só (torrent de muitos arquivos) volta a descompactar e
  instalar sozinho. O arquivo chegava com o código do link no nome, sem `.rar`, e o download
  terminava como "arquivos". Os que já terminaram assim se consertam na próxima abertura.
- Repack antigo da DODI (partes `data1.dd` em vez de `.doi`) instala sozinho e mostra a
  porcentagem. Ele caía no setup silencioso e ficava parado na tela da DODI. Medido no Attack on
  Titan 2: 21,5 GB em pouco mais de 5 minutos. Três defeitos saíram junto: o desempacotador
  fechava com uma das DLLs do repack, o índice do arquivo não abria, e sem o Visual C++ 2013 no
  Windows a instalação parava em "failed CRC check".

**Xbox**

- O login da conta voltou a funcionar atrás de VPN. Parte dos servidores de login da Microsoft
  fechava a conexão no meio; o Tungsten tentava só o primeiro e desistia, e com isso sumiam a
  presença, as conquistas e a lista de jogos. Agora ele testa todos e fica com o que responder.

**Tela**

- Ao trocar o modo de tela, a pergunta "manter ou restaurar" não aceita mais o mesmo aperto que
  pediu a troca. A tela trocava e voltava na hora.

## Limites conhecidos

- "Jogo da TV sem foco" não entra em jogos com anti-cheat (EasyAntiCheat, BattlEye e outros).
- O que foi medido no modo de duas telas foi medido com o Lies of P nesta máquina; outros jogos
  não foram testados um a um.
- A barra de tarefas escondida volta sozinha na próxima abertura do Tungsten se ele for fechado à
  força com um jogo aberto.
- O teste do instalador não foi rodado nesta versão.
- O repack antigo da DODI foi instalado de verdade sem apagar as partes. O modo que as apaga
  enquanto instala não foi exercitado com partes `.dd`.
