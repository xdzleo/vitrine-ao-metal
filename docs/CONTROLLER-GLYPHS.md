# Ícones dos controles

Os atalhos da biblioteca, ficha, downloads, ajustes e teclado usam os **PNGs
coloridos originais do Steam Input, distribuídos pela Valve**. Xbox usa A verde,
B vermelho, X azul e Y amarelo. PlayStation usa cruz azul, círculo vermelho,
quadrado rosa e triângulo verde. São arquivos prontos: não há desenho por IA,
recorte de ilustração do controle, fonte substituta nem recoloração pelo tema.

Os 22 arquivos originais estão em `assets/console/controller-originals/`.
Cada PNG importado mantém o SHA-256 do arquivo no cliente Steam. A origem exata
está em `assets/console/controller-provenance.json`, com os avisos em
`assets/console/CONTROLLER-NOTICES.md`. O fornecedor deste conjunto é a Valve;
não é um pacote publicado diretamente nos SDKs Sony/Microsoft.

O atlas BC7 RGBA de 1024×512 ocupa 512 KiB de texels e fica residente junto da
interface. O carregamento usa DirectStorage quando disponível, com o fallback
existente. Os botões continuam na mesma chamada de desenho DX12. Trocar a
família só muda as coordenadas do atlas; não lê disco/rede nem recompila shader.
Steam não precisa estar aberto ou instalado para exibir o pacote importado.

O shader usa as cores do arquivo e o alfa pré-multiplicado. O codificador de
capas força opacidade, por isso `--prepare-console-art` não o aplica a esse
atlas. A preparação dos botões usa o `texconv` oficial da Microsoft fora do
aplicativo, com executável e hash fixados em `scripts/controller-glyphs.py`.
A verificação da preparação confere cada bloco de pixels com o PNG original
antes de comprimir e mede o erro RGBA após decodificar o DDS. Nesta importação,
o erro médio por canal foi 0,141 numa escala de 0–255. Isso é uma medição de
compressão, não de latência de entrada.

Em **Ajustes → Controle**, Automático segue o dispositivo ativo (Sony HID
054c ou XInput); Xbox e PlayStation permitem escolher manualmente. A escolha
é salva. A opção manual também atende remapeadores que expõem o controle
PlayStation como Xbox virtual. Genéricos usam a convenção Xbox.

O mapeamento Sony é uso 1 = quadrado, 2 = cruz, 3 = círculo, 4 = triângulo,
conferido com o [SDL](https://github.com/libsdl-org/SDL/blob/main/src/joystick/hidapi/SDL_hidapi_ps4.c).
XInput lê o slot detectado. Os testes automatizados cobrem mapeamento,
preferências e estabilidade do layout em 4K; as capturas não substituem teste
físico com um controle PlayStation.

Preparação e capturas sem alterar a preferência salva:

```powershell
python scripts/controller-glyphs.py --steam 'C:\Program Files (x86)\Steam'
.\target\release\vitrine.exe --ui-size 3840x2160 --controller-icons xbox --shot xbox.bmp
.\target\release\vitrine.exe --ui-size 3840x2160 --controller-icons playstation --shot sony.bmp
.\target\release\vitrine.exe --settings --secao 4 --ui-size 3840x2160 --controller-icons playstation --shot controle.bmp
```

`--controller-icons` afeta somente as capturas com `--shot`. A preferência
normal do usuário é respeitada em outras execuções.

## Recuperação nativa

Os mesmos PNGs oficiais são convertidos em `assets/console/recovery/*.ico` para
recursos Win32 incorporados ao supervisor. Não há novos desenhos de botões.
A conversão mantém a licença e a atribuição já distribuídas em
`licenses/controllers`; tamanhos de 32, 64 e 128 pixels são escolhidos pelo GDI
conforme a resolução da superfície.
