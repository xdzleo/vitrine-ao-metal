# Matrix 3.1.0 — DLSS 5 pela ficha do jogo e no menu rápido, e o avatar sem travar o tema Xbox 360

> Atualize pelo menu (a partir da 1.10.0) ou instale o Setup por cima: contas, jogos, capas e ajustes
> continuam onde estavam.

**Os destaques**

- **DLSS 5 com um botão.** A ficha do jogo instala e remove, sem outro programa.
- **Ajuste com o jogo aberto.** O menu rápido ganhou uma tela do DLSS 5, toda pelo controle.
- **O avatar não segura mais o tema Xbox 360 em 20 quadros por segundo.**
- **Abrir um app logo depois de ligar o Matrix:** o app escolhido agora deve vir para a frente na primeira vez.

---

## DLSS 5

- **Instalar e remover:** na ficha do jogo, em Ajustes do jogo. O Matrix baixa cada peça de quem a publica,
  confere e só então mexe na pasta do jogo. Remover tira só o que ele pôs.
- **No menu rápido:** ligar e desligar, intensidade, estilo, detalhe, pele, contraste, cor, resolução do modelo
  e o resto da lista. Cada linha diz se a mudança vale na hora ou quando o jogo abrir de novo.
- **Já tinha DLSS 5 por outro programa?** O Matrix reconhece os mods mais usados e mostra os ajustes deles.
  O que outro programa instalou, ele não remove.
- **Jogos de 32 bits e de Vulkan** também entram. **Esta parte é experimental** (veja "O que saber").
- **Jogo com anti-cheat não recebe.** Um mod destes pode banir a sua conta.

## Tema Xbox 360 Metro

- **Avatar:** ele era desenhado a 20 quadros por segundo, e a página parada andava no ritmo dele. Agora vai até
  60, e cada quadro custa menos da metade do tempo.

## Área de trabalho

- **Troca de app:** o Matrix solta a frente antes de pedir a troca e tenta de novo se o Windows recusar. Assim
  que o app aparece, ele para de tentar.
- **Barra de apps:** os ícones reagem ao mouse do controle.
- **Teclado flutuante:** tem som e deixa ver o que está atrás. A opacidade fica em Configurações > Controle e
  aparelhos.

## Correções

- **ReShade:** a versão nova volta a ser encontrada, e o OptiScaler não é mais confundido com ele.

## O que saber

- **DLSS 5 precisa de uma placa NVIDIA RTX** e pesa nela. Use só em jogos de um jogador.
- **Em Vulkan e em 32 bits**, instalar e remover foi testado, mas a imagem dentro do jogo ainda não. Se o jogo
  não abrir, use "Remover DLSS 5" na ficha e abra uma issue.
- **Em jogo de Vulkan**, o ReShade entra numa lista do Windows que vale para o PC inteiro, mas só age nos jogos
  em que foi posto. Quando você remove o último, ele sai da lista.
- **O avatar e a troca de app** foram corrigidos e testados em partes, ainda não no uso do dia a dia. Se um app
  continuar sem abrir, mande na issue o arquivo `%LOCALAPPDATA%\Vitrine\mouse.log`.
- Jogos da loja do Xbox com pacote fechado não aceitam o mod.

## Créditos

- DLSS 5: [GITC Uplift](https://github.com/ghostinthecamera/GITC-Uplift) (MIT), [ReShade](https://reshade.me) e
  o Launchpad do iMMERSE. Nenhum deles vem com o Matrix: são baixados dos autores.

O Matrix não é afiliado à NVIDIA, à Microsoft, à Sony, à Valve, à Ubisoft nem às outras marcas citadas, nem ao
filme de mesmo nome. As marcas são dos seus donos.
