# Tungsten 1.14.0 — o novo nome, todos os saves da nuvem e a tela no Discord

A Vitrine agora se chama **Tungsten** na tela, com um ícone novo e uma animação de abertura.
Dá para baixar o save da nuvem de todos os jogos da conta Xbox de uma vez, o Discord transmite e
mostra a tela, e as conversas do Discord e do WhatsApp aparecem na hora ao abrir a aba.

> A atualização pelo menu funciona a partir da 1.10.0 (o supervisor não mudou). De uma 1.9.x,
> instale pelo Setup.

**Tungsten**

- O nome muda só no que aparece: janela, menus, avisos e instalador. O `vitrine.exe`, as pastas
  (`%LOCALAPPDATA%\Vitrine`, `C:\Program Files\Vitrine`) e a tarefa continuam com o nome antigo,
  para os dados e as atualizações seguirem funcionando.
- Ícone novo: um W usinado com um filamento aceso. Os atalhos antigos "Vitrine" são trocados.
- Animação de abertura de ~3,4 s: a faísca, o filamento acendendo, o metal e o nome. Qualquer
  botão pula. Desliga em Configurações › Som e movimento › Animação de abertura.

**Baixar todos os saves da nuvem**

- Configurações › Xbox › **Baixar todos os saves**: o save da nuvem de cada jogo da conta Xbox
  ativa vai para `Documentos\Saves da nuvem Xbox`, uma pasta por jogo, com um `relatorio.txt`.
- A linha mostra quantos já foram e quantos faltam, com uma barra, quantos têm save, quantos
  falharam e o jogo da vez. Seis jogos por vez; o resto do console segue respondendo.
- Apertar de novo baixa só o que faltou: o que já está na pasta é pulado.
- Saves grandes (Cyberpunk, Minecraft, Forza) ganham até 15 minutos, em vez de 45 segundos.

**Discord: a tela ao vivo**

- Transmitir a tela numa chamada (Go Live), com o som do PC, e assistir a transmissão de quem
  está na chamada, em tela cheia com A. Quem assiste ouve em estéreo.

**Conversas na hora**

- Discord e WhatsApp guardam neste PC, cifradas, a lista de conversas e as últimas mensagens:
  abrir a aba mostra tudo na hora, enquanto a conexão atualiza por trás.
- Selecionar uma conversa na lista mostra as mensagens sem abrir: não marca como lida nem manda
  confirmação de leitura.

**Desempenho**

- Com o Tungsten na tela, o desenho entra no agendamento de mídia do Windows (MMCSS) e o processo
  sai da economia de energia; com um jogo na frente, o contrário, e o jogo leva a CPU.
- As releases voltam a sair com PGO (otimização guiada por perfil), que a medição de agora
  confirmou mais rápida na tela inicial e nas configurações.

**Limites conhecidos**

- Baixar todos os saves: o download em lote foi feito de verdade com uma conta de 1.000 jogos
  (529 com save, 9 falharam: Darksiders, Horizon Chase Turbo e Goat Simulator são recusados pela
  nuvem; os outros 6 eram saves grandes que estouravam os 45 s). Com o novo limite, o Cyberpunk
  baixou inteiro em 50 s; Minecraft, Forza Horizon 3 e 4 e ONE PIECE não foram tentados de novo. A barra
  não foi vista na tela do console. Jogos só de console e de Xbox 360 não têm save que dê para
  baixar no PC.
- Abertura: conferida em capturas de vários instantes; o tempo real, o som e o pulo com um botão
  não foram vistos numa abertura de verdade, e o impacto no tempo de abertura não foi medido.
- Discord: transmitir a tela foi conferido na captura (4K para 720p); transmitir, assistir e o som
  não foram testados com conta real nem com outra pessoa.
- Conversas guardadas e prioridade: não foram conferidas numa sessão real nesta release.
