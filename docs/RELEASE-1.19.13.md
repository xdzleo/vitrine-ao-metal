# Tungsten 1.19.13 — o controle responde na metade do tempo

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Resposta do controle**

- Com o menu em movimento, o tempo do botão até a imagem na tela caiu de uns 4,5 ms para uns 2 ms
  (média, em 4K a 360 Hz com G-Sync). O Tungsten agora espera a hora do quadro primeiro e lê o
  controle por último; antes lia e depois esperava, e o botão apertado no meio ficava para o
  quadro seguinte.
- Com o menu parado nada muda: o primeiro toque já saía na hora.
- Se outra janela está por cima e quadros começam a se perder, o Tungsten volta sozinho a desenhar
  mais cedo.
- Vale para o menu do Tungsten. A resposta dentro dos jogos continua a mesma.

**Correções**

- Um botão podia se perder quando era apertado no mesmo instante que o botão Xbox.

## Validação

- 679 testes automáticos, nenhuma falha.
- Latência medida do toque simulado até a tela com o PresentMon, três vezes no jeito antigo e três
  no novo. O tempo do próprio controle e do Bluetooth não entra nessa conta.
- Não medido: telas de 60 e 120 Hz, placas AMD e Intel, e um controle físico.

## Limites conhecidos

- Os mesmos da 1.19.12.
