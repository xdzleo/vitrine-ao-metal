# As imagens do tema PS5ish

Arquivos do tema **PS5ish** para o Playnite, de David Griggs (davidkgriggs), versão 5.0.3,
licença MIT (ver `../LICENSE`): <https://github.com/davidkgriggs/PS5ish>.

As da tabela estão aqui **sem nenhuma alteração**: os bytes são os do repositório original (o SHA-256 de
cada um confere com o arquivo de origem). Dois foram só renomeados, para não confundir com os
ícones das outras plataformas, que o Tungsten não usa. O `vitrine.exe` os leva embutidos e os
reduz, uma vez, para o tamanho em que o XAML do tema os desenha (ver `src/ps5ish_folha.rs`).

| Arquivo | Origem no tema | SHA-256 (início) |
| --- | --- | --- |
| `BackToRow.png` | `source/Images/BackToRow.png` | `336b1f36ddf67145` |
| `GameGrid21-9.jpg` | `source/Images/GameGrid21-9.jpg` | `90fb817adff41bd4` |
| `install.png` | `source/Images/install.png` | `5100af64c4d8c714` |
| `IntroLogo.png` | `source/Images/IntroLogo.png` | `10cf7c7aa6423576` |
| `MoreGames.png` | `source/Images/MoreGames.png` | `614332487e2d4311` |
| `Plataforma_PC.png` | `source/Images/PlatformIcons/PC.png` | `96a7061891c7e397` |
| `Plataforma_Steam.png` | `source/Images/PlatformIcons/Steam.png` | `571aa02e85ba3967` |
| `PlaystationStore.png` | `source/Images/PlaystationStore.png` | `81bea16e484534b8` |
| `ProfilePicture.png` | `source/Media/ProfilePicture.png` | `7bc47714ce633292` |
| `PS5_Filters.png` | `source/Images/PS5_Filters.png` | `44a0c795d21d8491` |
| `PS5_Filters_Dark.png` | `source/Images/PS5_Filters_Dark.png` | `3258ab9cb7d01595` |
| `PS5_SearchIcon.png` | `source/Images/PS5_SearchIcon.png` | `7d2f142e4a12e0da` |
| `PS5_SearchIcon_Dark.png` | `source/Images/PS5_SearchIcon_Dark.png` | `f252e04de2f4d086` |
| `settings.png` | `source/Images/settings.png` | `8f96a3ccc2ffe8c0` |
| `settings_dark.png` | `source/Images/settings_dark.png` | `67334c69969c3c74` |
| `StoreBackground.jpg` | `source/Images/StoreBackground.jpg` | `59a24553e5dbacfb` |
| `Trophies.png` | `source/Images/Trophies.png` | `e9dd27d719ecc913` |
| `Trophy_Bronze.png` | `source/Images/Trophy_Bronze.png` | `6e25ceecd1ee492e` |
| `Trophy_Gold.png` | `source/Images/Trophy_Gold.png` | `3e42975916656ff7` |
| `Trophy_Silver.png` | `source/Images/Trophy_Silver.png` | `15fc93f5e57a2995` |

Não vêm do tema: `Trophy_Platinum.png`, `Nivel.png`, `Trofeu_Oculto.png` e as quatro
`Raridade_*.png`. São desenhos feitos aqui, por `../montar_trofeus.py`.

## Os sons (`../sons`)

Da pasta `source/audio` do tema, também sem alteração. O Playnite toca `navigation.wav` a cada
mudança de foco, `activation.wav` quando um botão de ligar e desligar muda, e `background.mp3`
em laço como música de fundo; o Tungsten faz o mesmo, nos volumes de fábrica do Playnite (ver
`src/sound.rs` e `src/musica.rs`).

| Arquivo | Origem no tema | SHA-256 (início) |
| --- | --- | --- |
| `activation.wav` | `source/audio/activation.wav` | `f42ee05addd134cc` |
| `background.mp3` | `source/audio/background.mp3` | `566e87668c34905b` |
| `navigation.wav` | `source/audio/navigation.wav` | `8e78d2a7ddb6d7f8` |

Os logotipos de marcas que aparecem em alguns destes arquivos (a sacola da PlayStation Store,
o da Steam e o do Windows) são marcas dos donos delas, e a arte e as capas que a foto da loja
(`StoreBackground.jpg`) traz são dos jogos e das editoras de cada um. O logotipo da abertura
(`IntroLogo.png`) é o da PlayStation, e os sons e a música podem ser de terceiros: o tema não diz
de onde vieram. A licença MIT cobre o trabalho do autor do tema, não as marcas nem essa arte
e esses sons.
