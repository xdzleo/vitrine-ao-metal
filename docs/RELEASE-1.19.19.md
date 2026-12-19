# Tungsten 1.19.19 — o tema Xbox 360, ligar e desligar monitores, e a barra do Windows sem fantasmas

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**O tema Xbox 360**

- **Um tema novo: a dash do Xbox 360 de 2008 (a NXE)**, refeita a partir do tema "Xbox 360 NXE
  Dashboard" de Neon Silicon para o Playnite, peça por peça e nas medidas dele: o carrossel de
  cartões que encolhem para a direita, o menu com os atalhos em cartões verdes, as barras do alto e
  de baixo, a página do jogo, o menu "Opções do jogo" e o guia. As outras telas (Configurações,
  Downloads, amigos) saem nas cores do tema.
- O cartão de cada jogo é a arte de fundo dele com a faixa escura do nome, feita uma vez por jogo.
- A letra é a do tema, a Titillium Web (licença OFL, que vai junto no Setup).
- **Nada da Microsoft vem no Tungsten.** Sem o pacote, o fundo é desenhado (verde em cima, o chão
  claro embaixo) e o logotipo é uma esfera prateada. Com o `.pthm` do tema instalado nas
  Configurações, entram os arquivos dele: o papel de parede da NXE, o logotipo, a música de fundo e
  os sons. Nos outros temas, o mesmo pacote só dá os sons.

**Ligar e desligar monitores (Configurações → Tela)**

- **O X liga ou desliga o monitor em foco.** Antes não havia como desligar, e ligar só acontecia
  escolhendo a tela como a do console (A), o que levava o Tungsten para ela e reiniciava. Ligado,
  ele entra à direita das outras telas, sem mudar a tela do console; desligado, as outras ficam
  onde estão.
- A tela do console e a última tela ligada não desligam (você ficaria sem imagem): aparece um aviso.
- O X nessa seção acionava a segunda linha da lista sem querer, e podia trocar a tela do console
  ou mudar "Jogos sempre nesta tela".
- **Com a seção aberta, a lista se atualiza sozinha**: a cada 2 segundos e na hora em que um
  aparelho é conectado. Antes, um monitor ligado no botão só aparecia depois de reabrir o Tungsten.
- **O monitor que o Windows conhece mas não está vendo** aparece como "Não detectada agora", com a
  dica do que fazer (ligar no botão, conferir o cabo e a entrada).
- A legenda do rodapé muda conforme o monitor em foco.

**A barra de tarefas do Windows**

- **As barras de monitores que saíram não aparecem mais.** O Windows esconde a barra de um monitor
  desligado fora da tela; o Tungsten achava que ela era da tela do console, e a prendia, soltava e
  mostrava. Numa máquina, foram 16 barras fantasmas em três dias, no mesmo Explorer em que o
  relógio da barra principal ficou parado (essa parada não se repetiu em teste; reiniciar o
  Explorer a desfez). Agora o Tungsten só mexe na barra que está numa tela de verdade.
- **Ao soltar, a barra fica como o Windows quer**, e não sempre à vista.
- **A barra da TV, com um jogo cobrindo a tela e outra pessoa no monitor**, é escondida pela mesma
  guarda de dentro do Explorer, que se solta sozinha se o Tungsten fechar ou cair. Antes era
  escondida de fora, várias vezes por segundo, e ficava escondida se o Tungsten caísse.
- Ao abrir, o Tungsten só devolve uma barra escondida que esteja numa tela de verdade.

## Validação

- Testes automáticos, nenhuma falha: 867 no app, e 49, 47, 10, 10 e 5 nos outros programas.
  Novos: o foco que não pula de linha quando a lista de telas muda, e a tela de cada barra de
  tarefas (normal, que se oculta sozinha, e a de um monitor que saiu).
- O teste de 30.000 apertos aleatórios no controle, com as mudanças de monitor e do tema.
- A guarda da barra de verdade, no Explorer desta máquina, com a DLL nova: presa, ela não volta
  nem com `ShowWindow`, e solta, volta; com o Tungsten caindo, ela volta sozinha em até 1 s.
- Os pedidos de ligar e desligar monitor foram conferidos só como validação do Windows, sem mudar
  a tela: só um monitor estava conectado.
- Ainda não validado nesta versão: ligar e desligar um monitor de verdade; a barra da TV com um
  jogo cobrindo a tela (precisa de duas telas); e o relógio da barra parado, que não se repetiu
  em teste.
