# Vitrine 1.9.8 — Loja Xbox e Steam, amigos, várias contas e saves entre Xbox e PC

Os jogos de PC da conta Microsoft e do Game Pass baixam e abrem pela Vitrine, sem Microsoft
Store nem app Xbox. A biblioteca da Steam também entra. Os amigos do Xbox e o chat ficam no
guia, dá para ter várias contas, e o save de um jogo pode vir do Xbox ou do PC.

**Loja Xbox e Game Pass**

- Os jogos de PC da conta Microsoft (comprados e do Game Pass) aparecem na aba Xbox. O
  pacote vem do CDN do Xbox, é descriptografado com a licença da conta e abre com o runtime
  aberto do Xodus Nexus, sem o Gaming Services do Windows.
- O login é o de um PC Windows: a página da própria Microsoft, numa janela da Vitrine. Com
  ele, o Xbox aceita a presença online e as conquistas dos jogos abertos por aqui.
- Pausar, retomar, cancelar e apagar o download pela ficha do jogo.

**Várias contas**

- **Contas da loja unificadas:** em Ajustes › Xbox, "Adicionar conta da loja" entra com mais
  uma conta Microsoft, e os jogos de PC e o Game Pass de TODAS aparecem juntos na aba Xbox.
  Cada jogo usa a licença da conta que o tem, sem trocar nada. Uma linha por conta, para
  remover (dois toques).
- **Conta Xbox trocável:** "Adicionar conta Xbox" guarda outra conta de saves, conquistas e
  amigos, e as guardadas aparecem abaixo para trocar com um toque, sem apagar nenhuma.
- As contas Xbox novas são registradas no mesmo dispositivo do PC, para as contas da loja
  continuarem válidas.

**Saves entre Xbox e PC**

- Na ficha do jogo, o botão "Save: Xbox · 28/07/2024" alterna entre as origens com save:
  **Xbox** (a nuvem), **PC** (Steam e Hydra, quando gravam no mesmo lugar), **Steam** (a nuvem
  local da Steam) e **Hydra** (a pasta do emulador do crack: Goldberg, CODEX, OnlineFix…). A
  mais recente vem marcada.
- Ao jogar, o save escolhido vai para onde a versão aberta lê (para a nuvem do Xbox, quando
  é a versão da loja). Ao fechar o jogo, o save sincroniza sozinho com as outras origens.
- Antes de sobrescrever qualquer origem, o que estava nela vai para
  `%LOCALAPPDATA%\Vitrine\saves-backup\<jogo>\<data>`.
- As pastas de save do PC vêm do manifesto do Ludusavi, o mesmo que o Hydra usa.
- A conversão é pelo nome: cada blob do Xbox casa com o arquivo do PC de mesmo nome.
  Conferido no Cuphead (o mesmo JSON nos dois lados). Jogo que cifra o save com chaves
  diferentes em cada loja (Dragon Ball Xenoverse 2, MGSV) não mostra o Xbox na escolha.
- Saves de Xbox original pela retrocompatibilidade também saem da nuvem.

**Steam e amigos**

- A biblioteca da Steam (comprados e família) entra na aba Steam; a Steam baixa e instala.
- Amigos do Xbox, conversas e pedidos de amizade no guia, com a mesma conta.

**Validação**

- 322 testes da Vitrine e 34 do supervisor passando; 90 da biblioteca de contas do backend.
- Saves, com a conta de verdade: Cuphead levantado com "PC · hoje" e "Xbox · 28/07/2024";
  Xbox → PC convertido numa cópia da pasta, byte a byte igual; envio para a nuvem conferido
  reenviando o mesmo contêiner (6 blobs, conteúdo igual depois).
- Conta da loja escolhida por nome: os mesmos 223 jogos, sem trocar a conta ativa; nome fora
  do cofre recusado em vez de cair na conta ativa.

**Limites**

- Adicionar uma segunda conta da loja e trocar a conta Xbox foram verificados em código e
  testes, ainda não com duas contas reais.
- A sincronização depois de jogar ainda não foi vista ponta a ponta num jogo aberto pela
  Vitrine; o envio para a nuvem corrigido nesta versão (data com sete casas) só foi
  exercitado com o mesmo conteúdo.
- Saves de Xbox 360 jogados num 360 ficam na nuvem antiga do 360, que não é acessível pelo
  PC.
- O `<base>` do Ludusavi (saves dentro da pasta do jogo) só é resolvido para jogos da loja
  Xbox e executáveis locais; para jogos da Steam, ainda não.
