# Tungsten 1.19.5 — capas no Catálogo, conquistas do Xbox que não se perdem e mods do Nexus que saem limpos

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Capas do Catálogo**

- Mais jogos com capa, principalmente os de console. O nome que as fontes escrevem passa a ser
  procurado também sem a etiqueta da frente (`[PS VR]`, `[Kinect]`, `Download …`), sem o número
  das listas de DS e 3DS (`5749 - Solatorobo`), com o artigo no lugar (`Raiden Project, The`), sem
  o numeral repetido (`Mafia III 3`) e sem sufixos como `Greatest Hits`, `Complete Season`,
  `UNDUB` e `Remaster`. Essas formas só valem quando nenhuma mais fiel achou nada: quem já tinha
  capa continua com a mesma.
- O nome do cartão também saiu limpo: os jogos de DS apareciam só com o número da lista.
- A busca de capas na loja da Steam, que roda sozinha em segundo plano, procura só o que está sem
  capa, começa pelos jogos de PC e tenta de novo, uma vez, os nomes que antes não acharam nada.

**Conquistas do Xbox**

- Com o Tungsten aberto por mais de cerca de 16 horas, nenhuma conquista ia mais para o Xbox: a
  renovação automática do token não renovava a conta de PC Windows. Agora renova pela mesma conta,
  confere que é a mesma pessoa e mantém as conquistas por eventos.
- Conquistas antigas de jogos de repack podiam sair como novas (e ir para o Xbox) quando o arquivo
  de conquistas estava trancado na abertura do jogo ou era lido no meio da gravação.
- A conquista que o Xbox não aceitou na hora (rede, token, conta ainda entrando) é tentada de novo,
  em vez de se perder.
- Um jogo aberto antes de a conta do Xbox entrar não perde mais as conquistas da Steam.
- A mesma conquista não aparece duas vezes (uma em português e outra em inglês).
- Conquista sem par de mesmo nome no Xbox avisa na linha de status, em vez de silêncio.
- Conquista revogada pelo Xbox não conta mais como obtida, e uma resposta de outro título não é
  aceita.

**Mods do Nexus**

- Dois mods que trocam o mesmo arquivo saem em qualquer ordem e o jogo volta ao original. Antes,
  tirar o mais antigo apagava o arquivo do mais novo, e o original do jogo podia se perder.
- Uma cópia que falha no meio (disco cheio) é desfeita e o arquivo original volta.
- O `plugins.txt` dos jogos da Bethesda guarda os nomes dos outros plugins byte a byte: nomes com
  acento não estragam mais. O plugin entra na ordem mesmo quando o pacote traz a pasta `Data`, e
  atualizar um mod não o joga para o fim da ordem de carga.
- Rede caída não vira mais "este jogo não tem página no Nexus".
- O instalador com opções (FOMOD) não trava num grupo de escolha única com opção obrigatória.

**Saves e jogo remoto**

- Saves do Xbox: o perfil do Baldur's Gate 3 e os saves do Lies of P casam com os do PC; a cópia
  baixada de uma conta não vale para outra; só vai o que mudou; o save mais novo não é trocado pelo
  mais velho.
- Jogo remoto: a queda do canal de sinalização não encerra a sessão já ligada; a transmissão que
  para por dentro avisa que parou; a contagem de convidados é atualizada.
