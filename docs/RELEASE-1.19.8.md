# Tungsten 1.19.8 — ícones novos, iniciar escondido com o Windows e a categoria Segurança

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.
> "Iniciar com o Windows" precisa do supervisor desta versão: instale pelo Setup para usá-lo.

**Iniciar com o Windows, como o Big Picture**

- Opção nova em Configurações → Sistema: **Iniciar com o Windows**. No login o Tungsten abre
  escondido, sem janela nem item na barra de tarefas, e fica lendo o controle.
- O botão Xbox/PS traz o Tungsten em tela cheia, na tela inicial. Com um jogo aberto, o botão
  continua abrindo o menu rápido por cima dele.
- Escondido, só o botão Xbox/PS o acorda: os outros botões e a Steam abrindo no login não o
  trazem para a frente.
- **Minimizar Tungsten**, no menu de energia, esconde de novo. Sem confirmação.
- Só a primeira abertura depois do login é escondida. Se o Tungsten reiniciar sozinho (troca de
  tela, queda), ele volta à vista.

**Segurança**

- Categoria nova em Configurações com o estado de três proteções do Windows: a segurança baseada
  em virtualização (VBS), a exigência de assinatura de drivers e o Secure Boot. São as que os
  cracks de hypervisor pedem desligadas.
- Cada uma desliga e religa daqui, com A duas vezes e a permissão do Windows. O VBS guarda o que
  havia antes e religar devolve exatamente aquilo. A assinatura de drivers vira o modo de teste do
  Windows, que só é aceito com o Secure Boot desligado; a tela avisa em vez de pedir permissão à
  toa. O Secure Boot só muda na placa-mãe, então a opção reinicia direto na configuração dela.
- Tudo vale depois de reiniciar, e a linha "Reiniciar o PC" avisa quando há mudança esperando.
  Com o BitLocker ligado, ele é suspenso por um reinício antes de cada mudança.

**Cara nova**

- Ícone do aplicativo novo: um W em brasa, chapado, sobre uma placa escura. Os tamanhos pequenos
  (16, 24 e 32 px) são desenhados à parte, com o W maior. A animação de abertura usa o mesmo W.
- Os pictogramas da interface trocaram de desenho: vêm de uma fonte própria, feita a partir do
  Phosphor Icons (licença MIT, que acompanha a instalação).

**Controle e mouse**

- LB e RB na tela inicial andam pelas abas do menu do alto.
- LT e RT na Biblioteca rolam a grade uma tela por vez, com o seletor junto.
- O seletor da Biblioteca acompanha o mouse ao passar por cima das capas.

**Downloads e Biblioteca**

- Jogo de PC com um arquivo `.md` (as licenças da Unreal, por exemplo) não vira mais "ROM de Mega
  Drive" nos Clássicos. Um `.md` só conta como ROM com a assinatura do cartucho. Os jogos que já
  tinham caído nos Clássicos assim voltam para a Biblioteca na próxima abertura (visto com o
  Phantom Blade Zero).

## Limites conhecidos

- O controle de verdade não foi usado nos testes: LB/RB, LT/RT e o botão Xbox/PS foram exercitados
  por testes e por uma mensagem que simula o botão.
- "Iniciar com o Windows" não foi testado num login real do Windows.
- As opções de Segurança não foram acionadas nesta máquina: mudam a segurança do Windows de
  verdade. A leitura do estado foi conferida.
- Jogos com crack de hypervisor continuam precisando das três proteções desligadas; com elas
  ligadas o carregador do crack fecha sem aviso.
- O teste do instalador não foi rodado nesta versão.
