# Vitrine 1.11.0 — Perfil completo, WhatsApp e jogos sempre em tela cheia

A foto do perfil no topo da Home abre o painel do perfil, como num console: todos os jogos
da conta Xbox e do RetroAchievements, com as conquistas de cada um. A tela de amigos ganhou o
WhatsApp, com conversas e chamadas de voz. E todo jogo abre em tela cheia, ocupando a tela
inteira, mesmo com a escala do Windows em 125% ou 150%.

> A atualização pelo menu funciona a partir da 1.10.0 (o supervisor não mudou). De uma 1.9.x,
> instale pelo Setup.

**Painel do perfil**

- Na Home, ande para a direita no menu do alto até a sua foto e aperte A.
- Cada jogo numa linha: capa, nome, conquistas obtidas, placar (G atual/total), barra de
  progresso e a porcentagem. O alto mostra o placar, as conquistas, os jogos e os completos.
- A abre as conquistas do jogo: ícone, descrição, placar e a data em que foi obtida, ou
  "Bloqueada" com quantos por cento dos jogadores têm.
- LB/RB troca entre Xbox e RetroAchievements; X atualiza; B volta.
- O perfil inteiro é baixado sozinho ao conectar a conta (se o último tem mais de seis horas)
  e ao abrir o painel (se tem mais de meia hora), com a porcentagem na tela. Fica guardado e o
  painel abre na hora.
- Xbox: a varredura do perfil traz todas as conquistas de uma vez; os jogos de Xbox 360 vêm
  um a um. Numa conta de 1.173 jogos: 38.916 conquistas, ~6,5 min na primeira vez e ~28 s nas
  seguintes (o que não mudou é reaproveitado).
- RetroAchievements: pela conta conectada em Configurações › Emuladores, console a console.

**WhatsApp na tela de amigos**

- Entrar pelo QR code, como um aparelho conectado (Aparelhos conectados › Conectar um
  aparelho no celular). A tela avisa antes que é um cliente não oficial.
- Conversas e grupos ao vivo; o histórico chega do celular uma vez e fica guardado cifrado,
  só para este usuário do Windows. Enviar é texto; mídia aparece como "[Foto]", "[Áudio]"…
- Chamadas de voz a dois e em grupo: Y liga para a conversa selecionada; chamada recebida
  toca em qualquer tela, A atende e B recusa. Chamada de vídeo é atendida só com voz.
- Com a Vitrine atrás (num jogo), mensagem e chamada viram notificação do Windows, com
  "Atender" e "Recusar".

**Jogos sempre em tela cheia**

- Configurações › Tela › "Jogos sempre em tela cheia" (ligada de fábrica).
- Escala do Windows: o executável do jogo deixa de ser ampliado pelo Windows ("Substituir
  dimensionamento: Aplicativo"), o que cortava a imagem no canto (Batman: Arkham Asylum a
  150%). Nunca por cima de uma escolha que já exista.
- Resolução salva diferente da tela vira a da tela antes de abrir, nos jogos Unreal 3,
  Unreal 4/5 e Unity; modo janela vira tela cheia. Cada arquivo tocado ganha uma cópia
  `.vitrine.bak`.
- Jogo aberto numa janela com borda perde a borda e ocupa o monitor inteiro.
- Testado no Batman: Arkham Asylum GOTY a 3840×2160 com escala de 150%: a janela cobre o
  monitor exatamente, sem corte.

**Fichas dos jogos**

- Jogo do Xbox e da Microsoft Store ganha descrição, arte e galeria: o mesmo jogo é achado
  pelo nome na loja da Steam.
- Jogo do catálogo, não instalado: a aba de conquistas mostra a lista completa (a loja só dava
  uns dez destaques).

**Também**

- **Corrigido:** as fotos dos amigos não eram reapontadas quando um ícone saía da memória de
  vídeo.

**Limites conhecidos**

- Jogos de Xbox 360: o serviço do Xbox só informa as conquistas já obtidas; as que faltam não
  aparecem. Jogo em que nada foi obtido tem a lista baixada quando é aberto no painel.
- RetroAchievements sem datas: o pedido que traz a data marcaria a pessoa como "jogando"
  aquele jogo no site. A aba não foi testada com uma conta de verdade.
- WhatsApp: mensagens e chamadas não foram testadas com uma conta de verdade antes desta
  versão. Cliente não oficial pode ir contra os termos do WhatsApp.
- Tela cheia: a resolução salva só é corrigida nos motores Unreal e Unity; os outros recebem a
  escala e a janela sem borda.
