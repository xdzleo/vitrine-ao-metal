# Recorte da biblioteca

O defeito aparecia ao abrir a ficha de um jogo, voltar e descer a grade: capas,
legendas e bordas invadiam os filtros e a marca. Também era reproduzível rolando
sem abrir a ficha. O descarte de linhas fora da tela mantinha uma linha de folga,
mas não existia recorte dos seus pixels na região da biblioteca.

Os elementos dos cartões agora carregam uma flag de recorte no campo de modo.
O vertex shader remove a flag e produz dois planos `SV_ClipDistance` usando os
limites superior e inferior da grade. Isso preserva as coordenadas da imagem,
o formato dos cantos e o sombreado. Cabeçalho, ficha, ajustes, teclado e rodapé
são desenhados fora desse escopo. A instância continua tendo 80 bytes e o
aplicativo continua usando uma chamada de desenho por quadro.

O teste `abrir_voltar_e_rolar_recorta_toda_a_grade_sem_alterar_o_cabecalho` usa o
tratador de entrada real nas resoluções 1280×720, 2560×1440 e 3840×2160. Confere a passagem
pela ficha, a volta, a rolagem, o recorte das capas e letras e a geometria do
cabeçalho. Os 169 testes em release passaram.

Para reproduzir a sequência no renderizador real:

```powershell
.\target\release\vitrine.exe --repro-scroll --ui-size 3840x2160 --shot repro.bmp
```

Esse modo exige `--shot`. Ele abre a ficha, volta, desce, sobe e desce novamente
usando os comandos da interface; não inicia um jogo. As capturas de antes e
depois ficam em `artifacts/scroll-regression`, ignorado pelo git.

Validação visual em 08/09/2026: o executável release renderizou a sequência em
720p e 1440p, com capturas obtidas do renderizador DX12. Ambas foram conferidas.
Em 1440p, a comparação de todos os pixels dos primeiros 280 pixels de altura
contra uma captura estática não encontrou diferença no cabeçalho, tanto na
rolagem simples quanto na sequência ficha → voltar → descer/subir. Os registros
da execução mantêm uma chamada de desenho por quadro. O executável atualizado
está em `target/release/vitrine.exe`.

O modo normal usa a resolução ativa da tela, com DPI por monitor e a cadeia
DX12 no mesmo tamanho. Portanto, uma tela configurada em 3840×2160 recebe
renderização nativa em 4K. `--ui-size` vale somente para capturas de diagnóstico;
os testes menores não reduzem a resolução do aplicativo. O log de inicialização
agora registra explicitamente as dimensões de renderização.

A conferência em 4K também encontrou espaçamentos que não acompanhavam as
fontes: caixas de botões, a área da conta, a busca e a distância entre linhas
de jogos. Acima de 2560 pixels de largura, essas medidas crescem juntas;
o texto continua rasterizado para a resolução de saída. O recorte e a navegação
usam a mesma geometria ampliada.

As capturas finais `roundtrip-4k-final.png`, `detail-4k.png` e `settings-4k.png`
foram conferidas em 3840×2160. Na sequência de navegação, os primeiros 420
pixels de altura do cabeçalho permaneceram idênticos à referência estática.
Os 169 testes passaram novamente, agora incluindo a resolução 4K.

Referência: [Microsoft, semânticas HLSL e SV_ClipDistance](https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/dx-graphics-hlsl-semantics).
