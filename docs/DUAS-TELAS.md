# Duas telas e jogo sem foco

## Tela conectada, mas desativada no Windows

Configurações › Tela também lista saídas presentes no cabo e desativadas pelo modo
"Somente monitor 1". Apertar A nessa tela a ativa e a escolhe para o console. Na
abertura normal, a Vitrine também tenta reativar a tela escolhida anteriormente.
As telas já ativas permanecem no arranjo; uma tela reativada entra à direita.
Se não houver resposta no cabo, a Vitrine usa a principal como antes. Capturas e
testes ocultos nunca ativam saídas de vídeo.

O monitor é identificado pelo caminho estável do Windows, e não pelo número 1/2,
que pode mudar. Essa operação ativa a saída de vídeo; ligar fisicamente uma TV em
standby depende de ela manter a conexão HDMI disponível e de seus próprios ajustes.

## Aparelhos e controle

Em **Configurações › Controle e aparelhos**, cada aparelho tem uma tela escolhida.
Os controles enviados para outra tela deixam de navegar na Vitrine, inclusive pelo
botão Guia. Teclados e mouses continuam sendo do Windows: a separação física deles
ainda depende da etapa do driver Interception, que não foi instalada por esta mudança.

**Jogo da TV sem foco** vem desligado. Ao ligar, com duas telas ativas, a Vitrine
pode carregar seu componente de compatibilidade no jogo acompanhado pela sessão.
Quando o foco real está na outra tela, o jogo recebe respostas locais de foco e
ativação para continuar lendo o controle. O foco real do Windows fica com a outra
pessoa. Abrir o menu da Vitrine, desligar a opção ou perder a conexão com a Vitrine
desativa esse comportamento; não é preciso descarregar a DLL enquanto o jogo roda.

São distribuídos componentes próprios para x86 e x64. Não há alteração dos arquivos
do jogo, instalação de serviço ou driver, nem necessidade de reiniciar o Windows.

## Quais jogos e limites

Vale para todo jogo aberto pela Vitrine que não tenha sinal de anti-cheat. Até a 1.19.6
valia só para onze executáveis de `native/background/profiles.txt`; a lista não é mais
consultada.

O auxiliar recusa sinais conhecidos de anti-cheat na origem da sessão, nos caminhos,
na instalação e nos módulos carregados. Recusa também varredura incompleta, diretório
com reparse points, identidade de processo alterada, janela de outro processo ou
arquitetura incompatível. `start_protected_game`, Easy Anti-Cheat e BattlEye estão
entre os bloqueios. Essa detecção não certifica que um jogo é isento de proteção;
ela não serve para habilitar o recurso em jogos protegidos ou contornar anti-cheat.
Um módulo protegido detectado depois desativa o comportamento local e gera aviso.

Prefira tela cheia sem bordas. O componente cobre, dentro do jogo:

- consultas e mensagens Win32 de foco e ativação, e `XInputEnable`, inclusive DLLs XInput
  carregadas mais tarde;
- Raw Input: joysticks e gamepads passam a ser registrados com `RIDEV_INPUTSINK`, o que
  inclui o que o jogo registrou antes de o componente chegar;
- DirectInput 8: controles pedidos com `DISCL_FOREGROUND` vão para `DISCL_BACKGROUND`, e um
  controle já aberto é trocado na primeira leitura que falhar sem o foco (nesse caso sem o
  modo exclusivo, então sem vibração por force feedback);
- teclado e mouse: consultas de estado, mensagens e leituras DirectInput em segundo plano
  voltam vazias enquanto o foco está na outra tela.

A área de trabalho e a barra de tarefas em primeiro plano contam como "a outra tela", e o
instante sem janela em primeiro plano (a cada troca de programa) mantém a última resposta.

Jogos que leem o controle pelo GameInput ou pelo Windows.Gaming.Input podem continuar
pausando: neles quem decide o foco é um serviço do Windows, fora do jogo. Tela cheia
exclusiva pode minimizar. Não se trata de duas sessões independentes do Windows.

## A guarda da TV

Fora do jogo, `src/guarda_tv.rs` cuida da tela enquanto o foco está na outra:

- um gancho de mouse de baixo nível recusa todo movimento e clique que cairia na TV, antes
  de o Windows aplicar; o cursor desliza pela borda. `ClipCursor` fica como segunda
  barreira (o Windows o desfaz a cada troca de janela, por isso não basta sozinho);
- os eventos de janela do Windows (aparecer, vir para a frente, mudar de lugar) levam para
  a tela do mouse, na hora, toda janela comum de outro programa que esteja na TV, inclusive
  as que já estavam lá; uma varredura repete isso. Tela cheia de outro programa e janelas
  do sistema (menu Iniciar, busca) não são movidas, e com uma delas na frente o mouse é solto;
- o jogo NÃO é posto "sempre no topo": isso escondia o menu rápido atrás dele.

A guarda continua valendo com o menu da Vitrine aberto por cima do jogo.

Com o jogo ou a Vitrine em primeiro plano, tudo é devolvido na hora. Limites: o controle
continua valendo também para apps do Windows que aceitam gamepad (Configurações, Loja) se
um deles estiver em primeiro plano no monitor; o som dos dois sai pelo mesmo aparelho; e os
avisos do Windows aparecem na tela principal.

## Diagnóstico e testes

O protocolo compartilhado tem 64 bytes e vincula PID, data de criação, janela e dono.
A Vitrine renova o lease a cada passagem da sessão; sem renovação por 2,5 segundos,
ou depois da saída do dono, os hooks ficam transparentes. Nenhuma tentativa é repetida
automaticamente após erro na mesma identidade de processo.

`cargo test --release --bins` compila os componentes e testa a lógica e persistência.
`scripts/game-background-smoke.py` verifica as DLLs reais com janelas ocultas de teste;
o modo com segunda tela simulada é identificado no relatório e não valida hardware,
controle físico, desempenho gráfico nem compatibilidade de um jogo comercial.

O motor de hooks é MinHook 1.3.4, revisão fixada em
`vendor/minhook/provenance.json`; a licença segue no instalador em `licenses/minhook`.

## A barra e as janelas em várias telas

`src/barra_console.rs` põe uma barra em cada monitor no modo livre (Configurações › Tela ›
**Barra do console em todas as telas**, ligada de fábrica). Com **Jogo da TV sem foco**
ligado e um jogo aberto, só a tela do console tem a barra: no outro monitor há outra pessoa,
e a barra do Windows dela fica. Sem jogo aberto, vale em todas.

- A barra do console lista as janelas de todas as telas; o número no canto do ícone é a tela
  (da esquerda para a direita) de quem não está ali. As outras listam só as janelas delas.
- LB/RB passam o foco de uma barra para a outra.
- Y arruma a janela: o direcional encaixa em metades e quartos, maximiza, solta e atravessa
  para o monitor vizinho; LB/RB a levam de tela em tela; A confirma; B desfaz. X divide a tela com outra janela; de novo, com a seguinte.
- Menu junta as janelas de todas as telas na desta barra; de novo, devolve cada uma.
- App aberto pela barra vem para a tela dela, e pelo controle o cursor vai junto.
- Mouse: clique traz ou minimiza, o direito manda para a próxima tela, o do meio fecha.

`src/encaixe.rs` faz os movimentos numa thread própria. Não há vigia de posição: cada gesto
é um pedido, e depois a janela é da pessoa. A barra do Windows é presa pela DLL em
`native/barra`; onde o Windows não tem barra, a faixa é reservada como appbar e devolvida ao
sair do modo livre ou fechar.

`src/memoria_telas.rs`: a tela que some (TV desligada, cabo, troca de resolução) e volta
recebe de novo as janelas que eram dela. O Windows tem três segundos para fazer isso antes;
janela que a pessoa moveu nesse meio tempo não é tocada. Não age com um jogo aberto
no Jogo da TV sem foco.

**Controle total das janelas** (Configurações › Tela, ligado de fábrica) só age com o controle
em uso nos últimos 15 segundos: a janela que nasce vai maximizada para a tela em que se está,
a frente é tomada mesmo quando o Windows recusa, e na barra o segundo X na mesma janela
encerra o programa sem perguntar. O Explorer e os processos do sistema nunca são encerrados.
