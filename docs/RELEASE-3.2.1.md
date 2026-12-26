# Matrix 3.2.1 — Alt+Tab e a barra do Windows de volta, todos os jogos no Armazenamento e a Steam controlada daqui

> Na 3.2.0, atualize pelo menu do Matrix. Na 3.1 ou antes, instale pelo Setup, por cima da versão que você tem.
> Contas, jogos, capas e ajustes continuam onde estavam.

**Os destaques**

- **Alt+Tab, tecla Windows e a barra de tarefas funcionam com o Matrix aberto.** Antes ele puxava a tela de volta.
- **Armazenamento mostra todos os jogos**, do mais pesado ao mais leve, e apaga por ali.
- **Downloads da Steam** com a porcentagem ao vivo, pausar, retomar e cancelar.
- **Abertura e Configurações mais rápidas.**

---

## Teclado e mouse com o Matrix aberto

- Alt+Tab, tecla Windows, Win+D e Win+E saem do Matrix e ele não volta sozinho. No teste, 8 de 8 trocas por Alt+Tab
  funcionaram; na versão anterior, nenhuma de 8.
- Ao sair pelo teclado ou pelo mouse, a barra que aparece é a do Windows. De volta ao Matrix, ela some de novo.
- Uma janela que aparece sozinha continua sem tirar da tela quem está no controle.

## Armazenamento

- Os jogos da Steam, da Epic, da Loja do Windows, os baixados pelo Matrix, os clássicos e as recompilações, com capa,
  tamanho e uma barra de peso.
- **Apagar:** o que o Matrix baixou, ele apaga, depois de copiar os saves que estiverem dentro da pasta do jogo. O que
  uma loja instalou sai pelo desinstalador dela.
- Um jogo guardado no disco de outro PC da rede aparece no fim da lista, sem a opção de apagar.

## Downloads

- **Steam:** a porcentagem vem direto dela, com velocidade e tempo restante. Pausar, retomar e cancelar valem na tela
  de Downloads e na ficha do jogo. Cancelar nunca desinstala um jogo que já estava instalado.
- **Capas:** a capa fica com o download até ele sair da lista.
- **Emuladores e recompilações** voltaram a baixar: eles paravam quando a cota de consultas do GitHub acabava.

## Clássicos

- O jogo baixado não some mais da lista quando o emulador dele ainda não está instalado.
- **PSP:** entra pelo núcleo PPSSPP do RetroArch.

## Velocidade

- **Abertura:** o primeiro quadro não espera mais pelo que não aparece nele. Num teste sem placa de vídeo, foi de
  1.600 ms para 115 ms. Numa placa de verdade ainda não medimos.
- **Configurações:** a tela parava até 584 ms ao receber o catálogo; agora, 17 ms.

## O que saber

- Ainda não testamos um jogo de PSP rodando, desinstalar de verdade pelas lojas, nem o Alt+Tab de dentro de um jogo.
- O quick resume continua experimental: salve antes de trocar de jogo.

O Matrix não é afiliado à NVIDIA, à Microsoft, à Sony, à Valve, à Epic nem às outras marcas citadas, nem ao filme de
mesmo nome. As marcas são dos seus donos.
