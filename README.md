<p align="center">
  <img src="docs/img/faixa.jpg" alt="Matrix: o seu PC vira um console" width="100%">
</p>

<h1 align="center">🟩 Matrix</h1>

<p align="center">
  <b>Ligue a TV, pegue o controle e jogue.</b><br>
  Todos os seus jogos numa tela só, em 4K, no ritmo do monitor. Nativo, em Rust e DirectX 12.
</p>

<p align="center">
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/xdzleo/matrix?style=for-the-badge&label=vers%C3%A3o&color=2CF085&labelColor=030605" alt="Última versão"></a>
  <img src="https://img.shields.io/badge/Rust-030605?style=for-the-badge&logo=rust&logoColor=2CF085" alt="Rust">
  <img src="https://img.shields.io/badge/DirectX_12-030605?style=for-the-badge" alt="DirectX 12">
  <img src="https://img.shields.io/badge/Windows_10_%7C_11-030605?style=for-the-badge" alt="Windows 10 e 11">
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇️ Baixar</b></a> ·
  <a href="#-leve-de-verdade">⚡ Leveza</a> ·
  <a href="#-do-catálogo-ao-jogo-sem-tocar-no-mouse">📦 Instalar jogos</a> ·
  <a href="#-por-dentro">🔬 Por dentro</a> ·
  <a href="#-cinco-consoles-num-só">🎨 Temas</a> ·
  <a href="#-no-celular">📱 Celular</a>
</p>

![Início do Matrix, com Balatro em destaque e a prateleira de jogos recentes](docs/img/inicio.jpg)

## ⚡ Leve de verdade

Sem Electron, sem navegador desenhando a tela, sem motor de jogo por baixo. Só Win32, DirectX 12 e muito cuidado.

![133 MB de memória, 0,099 ms por quadro, 1 chamada de desenho, 4 vezes menos memória de vídeo por capa, 2 ms de resposta, menos de 2% de um núcleo parado, 97 ms para 1.009 capas, 1.383 testes automáticos](docs/img/numeros.png)

<sub>📏 Medido, não estimado, em versões anteriores, numa RTX 5090 com Ryzen 9800X3D. As medidas são
de momentos diferentes; as capas são com o cache do Windows quente (a frio, 131 ms). No seu PC os números mudam.
<a href="docs/DESENVOLVIMENTO.md">Como foi medido</a>.</sub>

## 🎮 Tudo num lugar só

| | |
|---|---|
| 📚 **Uma biblioteca** | Steam, Xbox, Epic, GOG, Ubisoft, EA, Rockstar, Battle.net, Riot e jogos locais |
| 🕹️ **Clássicos e Recomp** | Emuladores prontos para jogar e um catálogo de ports recompilados para PC |
| 🟢 **Menu por cima do jogo** | Volume, FPS, ventoinhas, conquistas, amigos, captura e energia |
| 📥 **Downloads** | Torrent, Real-Debrid e links. Até 5 juntos, e o **Y** põe um na frente |
| 🔁 **Quick resume** 🧪 | Troque de jogo e volte de onde parou |
| 🏆 **Conquistas** | Xbox e Steam, na ficha, no menu e com aviso na tela |
| 💬 **Social** | Xbox, Discord, WhatsApp, Steam e Ubisoft na mesma tela |
| 🧩 **Mods com um botão** | DLSS 5, RenoDX e Nexus Mods, direto da ficha |
| ☁️ **Saves na nuvem** | Os do Xbox, baixados e enviados pela ficha |
| 👥 **Duas pessoas, um PC** | Uma joga na TV, a outra usa o monitor |

<table>
  <tr>
    <td width="50%"><img src="docs/img/biblioteca.jpg" alt="Biblioteca com três fileiras de capas"><br><p align="center">📚 <b>Biblioteca</b></p></td>
    <td width="50%"><img src="docs/img/ficha.jpg" alt="Ficha de Dark Souls III"><br><p align="center">🎬 <b>Ficha do jogo</b></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/menu-no-jogo.jpg" alt="Menu rápido com um jogo aberto"><br><p align="center">🟢 <b>Menu rápido, com o jogo aberto</b></p></td>
    <td width="50%"><img src="docs/img/quick-resume.jpg" alt="Lista de jogos guardados no quick resume"><br><p align="center">🔁 <b>Quick resume</b> 🧪</p></td>
  </tr>
</table>

## 📦 Do catálogo ao jogo, sem tocar no mouse

![Escolha, baixa, extrai, instala e jogue](docs/img/instalar.png)

**Como pegar um jogo:**

1. 🔗 Em **Configurações > Fontes**, adicione a sua fonte, no formato do Hydra.
2. 🔎 No **Catálogo**, ache o jogo. **Y** busca, **X** ordena.
3. 🅰️ Abra a ficha e aperte **Baixar**.
4. 🛋️ Largue o controle. O Matrix baixa, extrai e instala.
5. ▶️ Quando terminar, ele avisa na tela, e o jogo está na **Biblioteca**.

**Os repacks se instalam sozinhos.** Ninguém clica em "Avançar":

- 🤖 **Um piloto responde o instalador.** Ele aceita a licença, escolhe a pasta, recusa as ofertas e desmarca o "abrir o
  jogo", tudo numa área de trabalho invisível. Na sua tela só aparece a porcentagem.
- 🧠 **Reconhece a família do instalador.** Inno Setup, NSIS, MSI, InstallShield, WiX, Advanced Installer, 7-Zip, WinRAR,
  `.iso` e outras, cada uma com o seu modo silencioso.
- 🚀 **FitGirl e DODI têm um caminho direto**, que lê o pacote sem passar pelo instalador.
- 💾 **Economiza disco.** O `.zip`, o `.7z` e o `.rar` encolhem enquanto o jogo sai deles, e cada parte do repack já usada
  é apagada.
- 🧰 **Instala o que faltar.** Visual C++, DirectX e companhia, só os que o jogo pede e só com assinatura digital válida.

> [!NOTE]
> Se o instalador pedir senha, número de série ou algo que o piloto não entende, ele para e chama você.
> **O Matrix não traz jogos nem fontes.** Quem adiciona é você: baixe só o que tem direito de usar.

## 🔬 Por dentro

### 🧱 Capas em BC7, direto na placa

A capa é comprimida **uma vez**, por um codificador BC7 escrito aqui, em Rust. Dali em diante ela nunca mais é aberta: a
placa de vídeo lê os blocos do jeito que estão no disco.

![Uma capa em BC7, o zoom nos blocos de 4 por 4 e a diferença de tamanho](docs/img/bc7.jpg)

### 🚄 Do SSD ao pixel

![SSD, DirectStorage, VRAM, um desenho e tela](docs/img/caminho.png)

- **DirectStorage escrito à mão**, porque a biblioteca do Windows para Rust não traz.
- **O disco nunca entra no quadro.** Uma thread só dela lê as capas, e a placa guarda as que estão perto da tela.
- **Memória do quadro reservada uma vez.** Desenhar não pede memória ao Windows.

### 🪝 Uma DLL dentro do Explorer

Escondida de fora, a barra de tarefas sempre volta: basta o mouse encostar na borda ou um programa pedir atenção. Então o
Matrix resolve **de dentro**.

![O Matrix põe uma DLL de 105 KB dentro do explorer.exe, que segura a barra e se solta sozinha](docs/img/explorer.png)

### 🎯 E o resto da engenharia

| | |
|---|---|
| 🎮 **Controle lido na interrupção** | DualSense e Switch Pro por HID direto, numa thread própria e com fila sem travas |
| ⏱️ **Botão lido por último** | O Matrix espera a hora do quadro e só então lê o controle: de 4,5 para 2 ms |
| 😴 **Parado, dorme** | Sem nada mudando, o laço de desenho para |
| 🖼️ **O jogo não perde a tela cheia** | Uma peça dentro dele faz o menu abrir por cima sem a tela piscar |
| 💤 **Um jogo inteiro no SSD** 🧪 | O quick resume leva a RAM **e** a memória da placa, comprimidas em LZ4 |
| 🛟 **Se cair, volta** | Um supervisor separado reabre o painel, e o jogo continua aberto |
| 🛡️ **Longe de anti-cheat** | Achou proteção contra trapaça no jogo, nenhuma peça entra nele |
| ✅ **1.383 testes automáticos** | Só no programa principal, a cada versão |

## 🎨 Cinco consoles num só

Troque na hora, sem reabrir: **Matrix, PS5ish, Xbox Series, Xbox 360 Metro** e **Xbox 360 Blades**.

<p align="center"><img src="docs/img/temas.webp" alt="Os cinco temas passando um a um" width="100%"></p>

<table>
  <tr>
    <td width="50%"><img src="docs/img/tema-ps5ish.jpg" alt="Tema PS5ish"><br><p align="center"><b>PS5ish</b></p></td>
    <td width="50%"><img src="docs/img/tema-xbox-series.jpg" alt="Tema Xbox Series"><br><p align="center"><b>Xbox Series</b></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/tema-xbox-360-metro.jpg" alt="Tema Xbox 360 Metro"><br><p align="center"><b>Xbox 360 Metro</b></p></td>
    <td width="50%"><img src="docs/img/tema-xbox-360-blades.jpg" alt="Tema Xbox 360 Blades"><br><p align="center"><b>Xbox 360 Blades</b></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/guia-ps5ish.jpg" alt="Central de controle do PS5ish"><br><p align="center"><b>Central do PS5ish</b></p></td>
    <td width="50%"><img src="docs/img/guia-xbox-series.jpg" alt="Guia do Xbox Series"><br><p align="center"><b>Guia do Xbox Series</b></p></td>
  </tr>
</table>

## 📱 No celular

Abra o endereço de **Configurações > Celular** no mesmo Wi-Fi e digite o código. Sem instalar nada, e **até com o Matrix
fechado**: ligue-o já entrando num jogo, troque de tela, mexa no som ou use o celular como controle.

![Página do celular: início, jogo aberto, biblioteca, controle e telas](docs/img/celular.jpg)

## ⬇️ Instalar o Matrix

1. Baixe o **`Vitrine-…-Setup.exe`** da [última versão](../../releases/latest). *Vitrine* é o nome interno do Matrix.
2. Execute e aceite o pedido do Windows. O que faltar vem junto.
3. Pegue o controle. 🎮

As próximas versões chegam pelo próprio app, em **Configurações > Sistema > Atualizações**, e dá para voltar atrás.

> [!IMPORTANT]
> **Está na 3.1 ou antes?** Instale a 3.2 pelo Setup uma vez, por cima. O repositório mudou de nome, e as versões antigas
> não acham as novas sozinhas. Contas, jogos e ajustes continuam onde estavam.

**💻 Precisa de:** Windows 10 (2004) ou 11 de 64 bits, processador com AVX2 e placa com DirectX 12. O DLSS 5 pede uma
NVIDIA RTX, e o quick resume, uma NVIDIA.

**🧪 Experimental:** o quick resume ainda não foi provado em jogos de verdade. Salve antes de trocar de jogo.

O instalador não tem assinatura digital, então o Windows pode avisar que não o conhece. Cada versão traz o SHA-256.

## 🎮 Controles

Xbox, PlayStation e Switch Pro. Os ícones na tela acompanham o seu.

| Botão | O que faz |
|---|---|
| **A** / **B** | Abre / volta |
| **X** | Favorita, ordena ou abre as opções |
| **Y** | Busca. Em Downloads, põe o jogo na frente |
| **LB / RB** | Troca de aba |
| **LT / RT** | Pula páginas; segurado, voa |
| **Menu** | Configurações |
| **Xbox / PS** | Menu rápido. Segurado, troca de aplicativo |

## 📖 Saiba mais

🆕 [Novidades da 3.2.2](docs/RELEASE-3.2.2.md) · 🛟 [Recuperação](docs/RECUPERACAO.md) ·
📥 [Downloads e clássicos](docs/DOWNLOADS-CLASSICOS.md) · 📦 [Extração e repacks](docs/HATCHZIP-E-REPACKS.md) ·
👥 [Duas telas](docs/DUAS-TELAS.md) · 🎨 [O visual](DESIGN.md) · 🔧 [Compilar e medir](docs/DESENVOLVIMENTO.md)

🐛 Achou um problema? [Abra uma issue](../../issues).

## 🙏 Créditos

A biblioteca nasceu inspirada no [Omakade](https://github.com/btsouth/omakade). O Matrix também usa
[rqbit](https://github.com/ikatson/rqbit), [libtorrent](https://libtorrent.org),
[HatchZip](https://github.com/xevrion/hatchzip), [Xodus](https://github.com/xodus-gaming/xodus),
[Nexus](https://github.com/domsvoboda/nexus-backend), [DashX360](https://github.com/ZivvoZ/dashx360),
[Steam Cartridges](https://github.com/gunCannoli/steam-cartridges) (com o [Millennium](https://steambrew.app)) e outros projetos,
listados nas notas de cada versão. As licenças vão junto na instalação.

<sub>O Matrix não é afiliado à NVIDIA, à Microsoft, à Sony, à Valve, à Ubisoft nem às outras marcas citadas, nem ao filme de
mesmo nome. As marcas e as artes dos jogos são dos seus donos.</sub>
