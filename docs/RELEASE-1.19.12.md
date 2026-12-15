# Tungsten 1.19.12 — visual novo no app inteiro, troca de aplicativo no botão Xbox e o controle como mouse

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Visual novo**

- Todas as telas foram redesenhadas. Saíram o vidro, o neon e a cor diferente em cada tela. O
  fundo é grafite liso, e o laranja do W da marca marca onde você está: o item em foco fica
  inteiro laranja, com a letra escura, e dá para achar de longe.
- Letra própria, a Tungsten Sans, derivada da Barlow. Ela vai dentro do programa.
- A barra de progresso esquenta do vermelho escuro ao quase branco conforme o download avança.
- Jogo sem capa ganha uma cor fixa com o nome escrito, em vez do ícone genérico.
- O título grande do Início e da ficha sai no tamanho certo em 4K.

**Troca de aplicativo, como no modo Xbox**

- Segure o botão Xbox/PS para ver as janelas abertas, com a imagem ao vivo de cada uma. LB e RB
  andam, A abre, X fecha. Segurar vai direto para lá, sem passar pelo menu rápido; um toque
  continua abrindo o menu rápido.
- O aplicativo escolhido fica em tela cheia, do jeito que estava.

**O controle funciona nos outros aplicativos**

- Fora da Tungsten e dos jogos, o controle vira mouse e teclado: analógico esquerdo move o
  cursor, o direito rola, A clica (segurado arrasta), B é o botão direito, X apaga, LB e RB voltam
  e avançam, o direcional são as setas, Menu é Enter e View é Esc.
- Y abre um teclado flutuante no pé da tela, por cima do aplicativo, que continua em tela cheia.
  Se o campo de texto está embaixo, o teclado vai para cima.
- View e Menu segurados juntos por meio segundo desligam e ligam o mouse.
- Em jogos o mouse fica desligado. Se ele aparecer num jogo que a Tungsten não reconheceu, View e
  Menu desligam.

**Correções**

- A bateria não mostra mais "0%" quando o receptor está ligado e o controle, desligado.
- Mensagens de fontes, downloads e Real-Debrid que apareciam sem acento.
- O símbolo ™ e a seta → apareciam errados ou sumiam.
- "Atualizar" no rodapé do Recomp quando o port já está instalado e há versão nova.

## Validação

- 673 testes automáticos, nenhuma falha. Um novo monta as letras de 1280 a 7680 de largura.
- O teste "macaco do controle" aperta botões ao acaso em 20 milhões de passos e confere que nenhum
  foco sai da lista e que o B sempre leva de volta ao Início.
- As telas foram conferidas em imagem, em 1280×720, 1920×1080 e 3840×2160.
- A troca de aplicativo e o controle como mouse foram conferidos por teste e simulação, e não com
  um controle físico nesta versão.

## Limites conhecidos

- Se a Tungsten não estiver rodando como administrador, o Windows não deixa o controle mexer em
  programas abertos como administrador.
- Os mesmos da 1.19.11.
