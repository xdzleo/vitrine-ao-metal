# Gera o icone e a marca do Matrix e as texturas que saem deles:
#   assets/console/app.ico     16 a 256 px
#   assets/console/brand.png   1024 px, para a textura BC7 da marca
#   assets/console/boot-*.png  a marca gravada na esfera da abertura do tema Xbox
# O desenho e codigo: assets/console/fonte-icone/marca.py (precisa de Python com Pillow e numpy).
#
#     scripts/make-app-icon.ps1 [-Vitrine caminho\vitrine.exe]
#
# Com -Vitrine, refaz tambem os blocos BC7. (Arquivo em ASCII de proposito: o Windows
# PowerShell 5.1 le scripts sem BOM na pagina de codigo do sistema.)
param([string]$Vitrine)
$ErrorActionPreference = 'Stop'
$console = (Resolve-Path (Join-Path $PSScriptRoot '..\assets\console')).Path
$saida = Join-Path ([IO.Path]::GetTempPath()) ('matrix-icone-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $saida | Out-Null
try {
    foreach ($script in 'icone_matrix.py', 'abertura_camadas.py') {
        python (Join-Path $console "fonte-icone\$script") $saida
        if ($LASTEXITCODE) { throw "$script falhou" }
    }
    foreach ($nome in 'app.ico', 'brand.png', 'boot-metal.png', 'boot-luz.png', 'boot-ordem.png') {
        Copy-Item (Join-Path $saida $nome) (Join-Path $console $nome) -Force
    }
} finally {
    Remove-Item $saida -Recurse -Force
}
if ($Vitrine) { & $Vitrine --prepare-console-art $console }
