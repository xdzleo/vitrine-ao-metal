# innoextract

`innoextract.exe` 1.9, o binário oficial para Windows, sem modificação, de
<https://github.com/dscharrer/innoextract/releases/tag/1.9>. A assinatura PGP do autor
(Daniel Scharrer, chave `ADE9 6537 03D4 ADE0 E997 7581 2855 5A66 D7E1 DEC9`) foi
conferida antes de entrar aqui. Licença zlib; as das bibliotecas embutidas estão em
`license/`.

A Vitrine usa o innoextract para tirar do `Setup.exe` de um repack da DODI os arquivos
que ele mesmo usaria para instalar (`unarc.dll` e os descompactadores), sem abrir a
tela dele. Nada desses arquivos acompanha a Vitrine: eles vêm do repack baixado.
