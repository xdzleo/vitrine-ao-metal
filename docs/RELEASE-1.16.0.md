# Tungsten 1.16.0 — 1.500 ports na aba Recomp, o jogo baixado pelas fontes e emuladores que avisam da atualização

A aba **Recomp** passa a trazer o catálogo inteiro do RecompLauncher (mais de 1.500 ports de PC,
com capa e informações, entre eles o Hookshot 2.1), baixa o jogo pelas suas fontes e instala o
port sozinha. Os emuladores dizem quando há versão nova, a tela de amigos foi redesenhada, e a
sincronização de conquistas Steam → Xbox mostra antes o que vai destrancar.

> A atualização pelo menu funciona a partir da 1.10.0. De uma 1.9.x, instale pelo Setup.

**Aba Recomp**

- **O catálogo do RecompLauncher:** mais de 1.500 ports e recompilações, com capa, jogo original,
  autor, descrição, versão, data, tamanho, o que o port precisa, estrelas e licença do projeto.
  Os ports que a aba já tinha continuam como eram e só ganham a capa e os números.
- **Hookshot 2.1** (Ocarina of Time do Switch 2) está na lista, e a cópia do jogo que já está na
  biblioteca é achada sozinha.
- **Filtro por plataforma** (direcional para os lados), **busca** (Y) e **página** (LT/RT).
- **Instalar** baixa o pacote da release do projeto (com o SHA-256 conferido quando o catálogo o
  traz) e roda o preparo dele sem janela. **Atualizar** aparece quando sai versão nova.
- **Baixar o jogo pelas fontes:** quando falta a cópia e as fontes do Catálogo têm o jogo, o A
  abre uma folha com as opções (título, fonte, tamanho e data; as da plataforma do port
  primeiro). O jogo entra na fila de Downloads e, quando chega, o port é instalado com ele. Nos
  ports que só pedem a cópia no menu deles, a confirmação de instalar ganha "X Baixar o jogo".
- Y na folha continua servindo para quem já tem a cópia: diz onde ela está.

**Emuladores (Configurações → Clássicos)**

- Cada emulador mostra a versão instalada ou **"Atualização disponível: X → Y"**, e o topo da
  tela lista os que têm atualização pendente. Vale para DuckStation, PCSX2, RPCS3, Xenia,
  Ryujinx, Lichii e RetroArch.
- As versões vêm dos canais oficiais, conferidas ao abrir a tela e no máximo uma vez a cada seis
  horas; a lista aparece na hora e se refaz quando a resposta chega.

**Amigos e conversas**

- A tela tem três colunas (as abas, a lista e a conversa) e o direcional anda entre elas.
- **Menu de ações (X):** tudo o que dá para fazer com a linha ou a mensagem em foco, escrito por
  extenso. Antes cada botão fazia uma coisa diferente em cada aba. O que não tem volta (recusar,
  desconectar) pede um segundo A.
- A lista e a conversa rolam deslizando, a mensagem em foco fica acesa com a cor do serviço, e o
  rodapé mostra só o que vale na coluna em foco.

**Conquistas Steam → Xbox**

- A ficha diz, antes de sincronizar, quantas conquistas seriam destrancadas e quanto gamerscore
  elas somam.
- Com a Steam em português as conquistas voltam a casar: o Xbox responde em inglês, e o nome em
  inglês de cada uma agora é lido da página pública da Steam.
- Cada conquista destrancada pela sincronização avisa como se tivesse sido ganha agora (até
  cinco, uma a uma; o resto num aviso só).

**Saves da nuvem do Xbox**

- A ficha do jogo abre na hora com o que está no PC, e a nuvem vem depois. A sessão da nuvem fica
  guardada (cifrada, por 12 horas) em vez de ser aberta de novo a cada ficha (eram ~9 s).
- O save já baixado pelo "baixar todos" vale, e só é baixado de novo se não for recente.

**Launchers e janelas de fora**

- A moldura em volta da janela de um launcher segue a janela (que cresce ao carregar, é arrastada
  ou muda de escala) e usa a borda visível, sem a faixa escura em três lados.
- Janela que chega minimizada ou maximizada volta ao tamanho normal antes de ser posta no lugar,
  e a de tamanho fixo não é mais espremida.
- Uma janela maximizada com barra de título, num monitor sem barra de tarefas, não é mais tomada
  por jogo em tela cheia.

**Links do site**

- O botão "Install" do site de fontes chega à Tungsten já aberta (na frente, atrás de outra
  janela ou minimizada). Antes o link ficava esperando a próxima abertura.

**Limites conhecidos**

- Recomp: instalação real conferida com um port (Banjo: Recompiled). O preparo do Hookshot foi
  conferido até o construtor dele, não até o fim (leva de 10 a 45 minutos). Ports com instalador
  próprio, pacotes `.7z`/`.rar` e atualizar um port instalado não foram testados.
- Baixar o jogo pelas fontes: a busca e a tela foram conferidas com as fontes reais; um download
  de verdade seguido da instalação automática não foi rodado. A busca casa pelo nome do jogo, e a
  lista pode trazer outra região ou outra plataforma: quem escolhe é você. Se o download terminar
  com a Tungsten fechada, o port fica "Pronto para instalar" e espera o A.
- Emuladores: a consulta aos sete canais foi conferida; o aviso na tela não, porque o PC de
  testes não tinha emulador instalado. Emulador instalado antes desta versão não tem a versão
  anotada, e o aviso sai pela data do executável. Ryujinx e RetroArch só avisam depois de
  instalados ou atualizados uma vez pela Tungsten.
- Amigos, conquistas, saves e launchers: conferidos pelos testes automáticos; não com conta real
  nesta rodada.
- Links do site: quem atualiza pelo menu mantém o supervisor antigo; a Tungsten também vigia a
  pasta dos links, então o link chega do mesmo jeito.
