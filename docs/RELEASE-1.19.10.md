# Tungsten 1.19.10 — o Tungsten no celular, jogos do Xbox pela Loja do Windows e conquistas mais firmes

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Tungsten no celular**

Uma página para o celular, na rede de casa. Ao abrir, o Tungsten mostra na barra de status o
endereço e um código de 6 dígitos ("No celular, na mesma rede: http://192.168.x.x:8370 · código
123456"). O código é pedido só na primeira vez; depois o aparelho fica lembrado. Dá para pôr na
tela inicial, e a página abre como um app. O endereço e o código também ficam em
`%LOCALAPPDATA%\Vitrine\celular-endereco.txt`.

- **Biblioteca**: busca, abas Todos, Instalados, Xbox, Steam e Catálogo, capas e o estado de cada
  jogo (instalado, % baixando). A ficha tem **Baixar** (no catálogo, com as opções de cada fonte) e
  **Jogar no PC** nos instalados.
- **Downloads**: a mesma fila da TV, com velocidade e tempo que falta, a cada 2 s; pausar, retomar,
  tentar de novo e cancelar.
- **Jogando**: o jogo aberto no PC, **captura de tela** e **gravar/parar**, e a galeria das
  capturas recentes (miniaturas leves; tocar abre a imagem inteira, o vídeo baixa).
- **PC**: um gerenciador de tarefas. Os processos agrupados por programa, com CPU e memória de cada
  um e do PC inteiro, Aplicativos e Em segundo plano, filtro, e **Encerrar**. Os processos do
  Windows e do Tungsten não podem ser encerrados por ali.
- **Conquistas**: as 50 mais recentes, com jogo, origem e hora.

Segurança: só aparelhos da rede local; 5 códigos errados seguidos travam a entrada por 1 minuto;
o celular só manda baixar opções do próprio jogo, e as capturas só saem das pastas do Tungsten.
O Tungsten libera a porta 8370 no firewall do Windows só para a rede de casa (o Setup também). O
endereço mostrado é o da placa Ethernet ou Wi-Fi, mesmo com VPN ligada.

**Jogos do Xbox**

- **Baixar pela Loja do Windows, como o app Xbox, sem abrir o app**: o andamento, a velocidade,
  pausar e cancelar ficam na barra do Tungsten. O jogo fica registrado no Gaming Services, abre
  pelo Windows com o runtime e o anti-cheat originais (Gears of War: E-Day, com Easy Anti-Cheat) e
  é atualizado pela própria Loja.
- O jogo instalado pela Loja (ou pelo app Xbox) agora conta como instalado na biblioteca e abre
  pelo Tungsten com sessão, presença e conquistas. Antes só contava o que o Tungsten baixava para
  a pasta dele.
- Jogos do Ubisoft+ e do EA Play no Game Pass vão para o app Xbox: a Microsoft entrega para eles
  só um marcador de 10 MB, e o jogo de verdade é instalado pelo Ubisoft Connect ou pelo EA app. O
  Tungsten baixava o marcador e dava o jogo como instalado (Assassin's Creed Valhalla, Watch Dogs 2).
- Apagar um jogo instalado pela Loja abre Aplicativos instalados do Windows.

**Conquistas**

- **Login do Xbox que caía ao acaso**: nesta rede o servidor da Microsoft fechou 7 de 18
  renovações. Agora são três tentativas com conexão nova, a renovação que falha volta em 5 min (e
  não em 4 h), e a entrada que falha por rede tenta de novo sozinha sem abrir a janela de login. Era
  a causa mais provável de conquistas que às vezes não iam para o Xbox.
- Repacks: o arquivo de conquistas lido no meio da gravação, bem na abertura do jogo, fazia as
  antigas saírem como novas (e destrancarem no Xbox). Arquivo vazio ou pela metade não conta mais.
- Uma conquista não é mais descartada como "sem par no Xbox" quando a Steam não respondeu.
- Xbox → Steam: duas conquistas com o mesmo nome não destrancam a errada; falha de rede não fica
  guardada como "não existe".
- RetroAchievements com o RetroArch aberto antes do Tungsten: a conquista sai com nome e emblema.

## Limites conhecidos

- O Baixar pela Loja do Windows usa a conta que está na Loja deste PC; jogo de outra conta guardada
  no Tungsten é recusado (com o motivo). Um download inteiro por esse caminho não foi feito pelo
  Tungsten; o pedido, a recusa e o jogo instalado foram testados ao vivo (o E-Day foi instalado
  pela mesma API à mão).
- A página do celular foi testada pelo próprio PC no endereço da rede de casa (código, lista,
  capturas reais, encerrar um processo de verdade), não num celular. Jogar, captura e conquistas
  pelo celular foram testados com respostas de exemplo.
- Com o ProtonVPN (ou outra VPN) ligado, pode ser preciso permitir conexões da rede local nele.
- A gravação sai em .mkv, que o iPhone não reproduz direto.
- As conquistas recentes começam vazias: só as feitas a partir desta versão aparecem.
- O teste do instalador não foi rodado nesta versão.
