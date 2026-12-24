# Captura de mídia

A captura utiliza FFmpeg em processo separado, com as bibliotecas compartilhadas
da distribuição LGPL do BtbN. O painel continua utilizando Rust/DirectX 12.

- Projeto: https://ffmpeg.org/
- Licença: GNU LGPL v3, reproduzida em `media/LICENSE.txt`.
- Fonte do FFmpeg: https://github.com/FFmpeg/FFmpeg/tree/9b0578816c
- Receita de compilação: https://github.com/BtbN/FFmpeg-Builds
- Binário e SHA-256 exatos: `provenance.json`.

O componente pode ser substituído/recompilado a partir das fontes; não há
verificação de assinatura em execução que impeça substituir essas bibliotecas.
A verificação de hashes do empacotador serve para reproduzir a distribuição
oficial da Vitrine. Uma compilação modificada pode atualizar esse manifesto.

O FFmpeg é software livre, sem garantia. As marcas e os codecs mencionados
pertencem aos respectivos titulares. A captura não contorna proteção de conteúdo
nem injeta código no jogo.

A pequena integração WASAPI da Vitrine usa interfaces do Windows SDK, conforme
a documentação Microsoft de captura de áudio por processo:
https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/
