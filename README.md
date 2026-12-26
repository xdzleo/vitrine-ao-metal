<p align="center">
  <img src="docs/img/faixa.jpg" alt="Matrix: o seu PC vira um console" width="100%">
</p>

<p align="center">
  <a href="../../releases/latest"><b>Baixar</b></a> ·
  <a href="#o-que-ele-faz">O que ele faz</a> ·
  <a href="#temas">Temas</a> ·
  <a href="#no-celular">No celular</a> ·
  <a href="#controles">Controles</a> ·
  <a href="docs/DESENVOLVIMENTO.md">Desenvolvimento</a>
</p>

# Matrix

**Ligue a TV, pegue o controle e jogue.** O Matrix é uma tela de console para Windows: junta os jogos da Steam,
do Xbox, das outras lojas, os locais e os clássicos num lugar só, e tudo se alcança do sofá.

É um programa nativo, em **Rust, Win32 e DirectX 12**. Sem navegador e sem motor de jogo por baixo: a tela inteira
sai em **uma chamada de desenho por quadro**.

![Início do Matrix, com Balatro em destaque e a prateleira de jogos recentes](docs/img/inicio.jpg)

## O que ele faz

| | |
|---|---|
| 🎮 **Uma biblioteca só** | Steam, Xbox, Epic, GOG, Ubisoft, EA, Rockstar, Battle.net, Riot, jogos locais, emuladores e ports recompilados. |
| ⚡ **Menu rápido por cima do jogo** | Volume, FPS, ventoinhas, conquistas, amigos, captura e energia, sem sair da partida. |
| ⬇️ **Downloads** | Torrent, Real-Debrid e links. Até 5 ao mesmo tempo, com um botão para pôr um na frente. |
| 🔁 **Quick resume** *(experimental)* | Troque de jogo e volte de onde parou. O anterior espera no SSD. |
| 🏆 **Conquistas** | Do Xbox e da Steam, na ficha, no menu e com aviso na tela. |
| 💬 **Amigos** | Xbox, Discord, WhatsApp, Steam e Ubisoft na mesma tela. |
| 🧩 **Mods** | DLSS 5, RenoDX e Nexus Mods instalados pela ficha do jogo. |
| ☁️ **Saves** | Os do Xbox na nuvem, baixados e enviados pela ficha. |
| 📱 **Pelo celular** | Ligue o PC na TV, abra um jogo ou use o celular como controle. |
| 🖥️ **Duas telas** | Um joga na TV enquanto outra pessoa usa o monitor. |

<table>
  <tr>
    <td width="50%"><img src="docs/img/biblioteca.jpg" alt="Biblioteca com três fileiras de capas"></td>
    <td width="50%"><img src="docs/img/ficha.jpg" alt="Ficha de Dark Souls III"></td>
  </tr>
  <tr>
    <td align="center"><b>Biblioteca</b></td>
    <td align="center"><b>Ficha do jogo</b></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/menu-rapido.jpg" alt="Menu rápido com volume, FPS, ventoinhas e social"></td>
    <td width="50%"><img src="docs/img/temas.jpg" alt="Escolha de temas nas Configurações"></td>
  </tr>
  <tr>
    <td align="center"><b>Menu rápido</b></td>
    <td align="center"><b>Configurações</b></td>
  </tr>
</table>

## Temas

O tema da casa é o Matrix. Os outros quatro refazem as telas dos consoles, e a troca é na hora.

<table>
  <tr>
    <td width="50%"><img src="docs/img/tema-ps5ish.jpg" alt="Tema PS5ish"></td>
    <td width="50%"><img src="docs/img/tema-xbox-series.jpg" alt="Tema Xbox Series"></td>
  </tr>
  <tr>
    <td align="center"><b>PS5ish</b></td>
    <td align="center"><b>Xbox Series</b></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/tema-xbox-360-metro.jpg" alt="Tema Xbox 360 Metro"></td>
    <td width="50%"><img src="docs/img/tema-xbox-360-blades.jpg" alt="Tema Xbox 360 Blades"></td>
  </tr>
  <tr>
    <td align="center"><b>Xbox 360 Metro</b></td>
    <td align="center"><b>Xbox 360 Blades</b></td>
  </tr>
</table>

## No celular

Abra o endereço mostrado em **Configurações > Celular**, no mesmo Wi-Fi, e digite o código. Não precisa instalar
nada, e funciona até com o Matrix fechado: dá para ligá-lo já entrando num jogo.

![Página do celular: início, jogo aberto, biblioteca, controle e telas](docs/img/celular.jpg)

## Rápido de verdade

Números medidos, não estimados:

| | |
|---|---|
| Processador por quadro | **0,129 ms** (mediana) |
| Chamadas de desenho por quadro | **1** |
| Parado na tela | **0,16% a 0,31%** de um núcleo |
| Achar 51 jogos instalados | **2,6 ms** |
| Carregar 1009 capas | **97 ms** |
| Torrent, nos primeiros 25 segundos | **1,8 a 3,3 vezes** o que a 3.1 baixava |

<sub>RTX 5090 e Ryzen 9800X3D, em 2560x1440 a 359 Hz, em versões anteriores. O torrent foi medido na 3.2, com quatro
arquivos, numa internet de 1 Gbps. No seu PC os números mudam. Como foi medido:
<a href="docs/DESENVOLVIMENTO.md">desenvolvimento</a> e <a href="docs/DOWNLOADS-CLASSICOS.md">downloads</a>.</sub>

## Instalar

1. Baixe o **`Vitrine-…-Setup.exe`** na [última versão](../../releases/latest).
2. Execute e aceite o pedido do Windows. O que faltar, como o Visual C++, vem junto.
3. Abra o **Matrix** pelo Menu Iniciar e pegue o controle.

As próximas versões chegam pelo próprio app, em **Configurações > Sistema > Atualizações**, e dá para voltar à
anterior. Contas, jogos, capas e ajustes continuam onde estavam. **Está na 3.1 ou antes?** Instale a 3.2 pelo Setup
uma vez: o repositório mudou de nome, e as versões antigas não acham as novas sozinhas.

**Precisa de:** Windows 10 (2004) ou 11 de 64 bits, processador com AVX2 e placa com DirectX 12. O DLSS 5 pede uma
NVIDIA RTX, e o quick resume, uma placa NVIDIA.

> O instalador não tem assinatura digital, então o Windows pode avisar que não o conhece. Cada versão traz o
> SHA-256 do arquivo para você conferir.

## Controles

Funciona com controles de Xbox, PlayStation e Switch Pro. Os ícones na tela acompanham o seu.

| Botão | O que faz |
|---|---|
| **A** | Abre ou confirma |
| **B** | Volta |
| **X** | Favorita, ordena o Catálogo ou abre as opções |
| **Y** | Busca. Em Downloads, põe o jogo na frente |
| **LB / RB** | Troca de aba |
| **LT / RT** | Pula páginas; segurado, rola rápido |
| **Menu** | Configurações |
| **Xbox / PS** | Menu rápido. Segurado, troca de aplicativo |

## Saiba mais

- [Novidades da 3.2.0](docs/RELEASE-3.2.0.md)
- [Instalação](docs/INSTALACAO.md) e [recuperação](docs/RECUPERACAO.md)
- [Downloads e clássicos](docs/DOWNLOADS-CLASSICOS.md)
- [Duas telas](docs/DUAS-TELAS.md)
- [O visual](DESIGN.md)
- [Compilar, terminal, medidas e estrutura do código](docs/DESENVOLVIMENTO.md)

Achou um problema? [Abra uma issue](../../issues).

## Créditos

A biblioteca nasceu inspirada no [Omakade](https://github.com/btsouth/omakade). O Matrix também usa
[rqbit](https://github.com/ikatson/rqbit), [libtorrent](https://libtorrent.org),
[HatchZip](https://github.com/xevrion/hatchzip), [Xodus](https://github.com/xodus-gaming/xodus),
[Nexus](https://github.com/domsvoboda/nexus-backend), [DashX360](https://github.com/ZivvoZ/dashx360) e outros
projetos, listados nas notas de cada versão. As licenças vão junto na instalação.

O Matrix não é afiliado à NVIDIA, à Microsoft, à Sony, à Valve, à Ubisoft nem às outras marcas citadas, nem ao filme
de mesmo nome. As marcas e as artes dos jogos são dos seus donos.
