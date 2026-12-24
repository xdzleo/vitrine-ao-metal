# Vitrine 1.12.0 — Fotos e vídeos no WhatsApp, conquistas também na Steam e duas telas

O WhatsApp mostra as fotos, os vídeos e as figurinhas das conversas, com a foto de cada
pessoa nos grupos, e abre foto e vídeo na tela cheia, com som. Conquistas ganhas num repack ou
num jogo do Xbox podem ser desbloqueadas também na Steam. E a Vitrine divide o PC com quem usa
a outra tela sem tirar o teclado e o mouse da pessoa.

> A atualização pelo menu funciona a partir da 1.10.0 (o supervisor não mudou). De uma 1.9.x,
> instale pelo Setup. A 1.11.1 não chegou a ser publicada; o que ela trazia está aqui.

**WhatsApp: fotos, vídeos, figurinhas e nomes**

- Fotos, vídeos e figurinhas aparecem desenhados na conversa. Foto e vídeo vão num balão, com
  quem mandou em cima e a legenda embaixo; o vídeo mostra a miniatura com o botão de play.
- **X abre na tela cheia** a foto ou o vídeo da mensagem no pé da conversa. A foto aparece
  inteira, sem esticar; o vídeo toca **com som**, A pausa, continua ou vê de novo, B fecha.
- Nos grupos, **a foto de cada pessoa** fica ao lado das mensagens dela (a inicial do nome,
  para quem não tem foto ou a esconde).
- **Tudo fica guardado neste PC:** as fotos de perfil de todas as conversas e de quem escreve
  nos grupos, as fotos, figurinhas e vídeos de até 48 MB são baixados em segundo plano assim
  que conecta, e a conversa aberta passa na frente. Vídeo maior (até 256 MB) baixa ao abrir.
  Os originais ficam em `%LOCALAPPDATA%\Vitrine\whatsapp\midia`.
- Nomes: o nome salvo na agenda do celular vem primeiro, depois o do perfil e por fim o número.
  Quem aparecia só como "Contato" (o endereço novo do WhatsApp, sem número) passa a aparecer
  pelo número ou pela agenda, também como autor nos grupos.
- No menu rápido, **EasyFPS** e **Social** aparecem sem precisar rolar.
- Chamada do WhatsApp num PC sem microfone agora completa, mandando silêncio (antes era
  recusada com "Nenhum microfone encontrado").

**Conquistas também na Steam** (Configurações › Aplicativos, desligada de fábrica)

- Conquista ganha num repack ou num jogo do Xbox é desbloqueada também no mesmo jogo da sua
  conta Steam. Desbloquear na Steam é permanente e público, por isso a opção vem desligada.
- Repack: o jogo e a conquista vêm exatos do próprio repack. Xbox: o jogo é achado na Steam
  pelo nome (instalados e loja) e a conquista pelo nome, sem ligar para acentos, maiúsculas e
  pontuação, no idioma da Steam ou em inglês. O resultado aparece num aviso.
- A Steam precisa estar aberta e o jogo precisa estar na conta.

**Overlay da Steam desligado** (Configurações › Aplicativos)

- Desliga o overlay da Steam (Shift+Tab, avisos e contador de FPS da Steam por cima do jogo).
  A Steam guarda essa opção ao fechar; se precisar mudar com ela aberta, a Vitrine a fecha,
  muda e abre de novo. Confere a cada jogo, para o caso de alguém religar pelo cliente.

**Perfil: aviso do download**

- Ao abrir o perfil ainda não baixado, um cartão mostra "Baixando o seu perfil", a etapa, a
  porcentagem e a barra, em qualquer tela, e vira "Perfil baixado" ao terminar. A atualização
  sozinha, em segundo plano, não mostra nada.

**Duas telas, duas pessoas**

- **O controle não toma o foco.** Antes, com alguém usando a outra tela, qualquer botão do
  controle trazia a Vitrine para a frente e o teclado da outra pessoa passava a ir para ela.
  Agora o controle anda na Vitrine sem tirar o foco de ninguém.
- **A Vitrine não rouba o foco sozinha.** No botão Guia, no fim de um jogo e em mensagens de
  erro, ela só sobe para a frente na própria tela.
- **Janela de quem usa a outra tela vai para a tela dele.** A tela do console é a principal do
  Windows (por causa dos jogos em tela cheia), e janela nova abria nela, onde entrava na
  Vitrine (ou, se fosse a Steam, era minimizada). Agora, com o mouse na outra tela, ela é
  levada para a tela do mouse. Jogos, launchers e o que a Vitrine abre continuam na TV.
- Sem outra tela disponível no cabo, a Vitrine continua na principal.
- **Tela conectada, mas desativada no Windows:** Configurações › Tela permite ativá-la
  e escolhê-la. A abertura normal também tenta reativar a tela do console já guardada,
  inclusive depois de usar "Somente monitor 1". O número 1/2 não é usado como identidade.
- **Controle e aparelhos** lista controles, teclados e mouses e guarda a tela de cada um.
  Controles destinados a outra tela deixam de comandar a Vitrine e o Guia dela.
- **Jogo da TV sem foco**, desligado inicialmente: componente opcional de 32/64 bits
  para perfis explícitos, com verificações de compatibilidade e bloqueio de sinais
  conhecidos de anti-cheat. O foco real do Windows fica com a pessoa na outra tela.

**Limites conhecidos**

- O Windows tem um foco real de teclado só. O modo opcional cobre consultas e mensagens
  Win32 e `XInputEnable`; jogos que checam foco por outros caminhos podem continuar pausando.
  Tela cheia exclusiva pode minimizar. Prefira tela cheia sem bordas.
- Os testes de DLL usam programas sintéticos ocultos, com duas telas físicas ou consulta
  de monitor simulada identificada no relatório. Cada jogo comercial ainda precisa ser validado.
- A lista de perfis e os limites estão em [Duas telas](DUAS-TELAS.md).
- Teclado e mouse físicos separados para a TV ainda dependem da integração do driver
  Interception. Esta mudança não instala driver nem reinicia o computador.
- Vídeos do WhatsApp gravados em pé no celular são desvirados pela marcação de giro do arquivo;
  esse caso não foi testado com um vídeo real de celular.
- O WhatsApp apaga do servidor a mídia antiga: para essas, fica a miniatura ou o texto "[Foto]".
- A ponte de conquistas para a Steam foi testada até o passo anterior ao desbloqueio (que seria
  permanente na conta de teste).
- O overlay desligado foi conferido com o Cuphead: o overlay da Steam não abriu mais.
- Chamada do WhatsApp: a primeira chamada real tocou, foi atendida e o som da conversa tocou
  aqui; que o áudio daqui chegou do outro lado ainda não está confirmado.
