# Desenha o emblema da Vitrine em vidro liquido e gera os dois arquivos que o
# projeto consome: assets/console/app.ico (16 a 256 px, entradas PNG) e
# assets/console/brand.png (1024 px, de ponta a ponta, para a textura BC7 do
# cabecalho). Depois deste script:
#
#     vitrine.exe --prepare-console-art assets/console
#
# O emblema mantem a ideia da marca anterior - um portal aberto, uma janela
# iluminada e um caminho para frente - sem letra e sem marca de terceiros:
# dois arcos de vidro sobrepostos, luz atravessando o da frente, sobre uma
# placa escura com luz violeta e ciano. Tudo vetorial, GDI+ com suavizacao;
# nenhuma imagem de terceiros entra no resultado.
#
# (Arquivo em ASCII de proposito: o Windows PowerShell 5.1 le scripts sem BOM
# na pagina de codigo do sistema.)
param(
    [string]$Root = (Join-Path $PSScriptRoot '..\assets\console')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function Color($a, $hex) {
    [System.Drawing.Color]::FromArgb($a, [Convert]::ToInt32($hex.Substring(0, 2), 16),
        [Convert]::ToInt32($hex.Substring(2, 2), 16), [Convert]::ToInt32($hex.Substring(4, 2), 16))
}

function RoundRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $p.AddArc($x, $y, 2 * $r, 2 * $r, 180, 90)
    $p.AddArc($x + $w - 2 * $r, $y, 2 * $r, 2 * $r, 270, 90)
    $p.AddArc($x + $w - 2 * $r, $y + $h - 2 * $r, 2 * $r, 2 * $r, 0, 90)
    $p.AddArc($x, $y + $h - 2 * $r, 2 * $r, 2 * $r, 90, 90)
    $p.CloseFigure()
    $p
}

# Um portal: alto em semicirculo, base levemente arredondada.
function Arch([float]$x, [float]$y, [float]$w, [float]$h) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $foot = $w * 0.12
    $p.AddArc($x, $y, $w, $w, 180, 180)
    $p.AddArc($x + $w - 2 * $foot, $y + $h - 2 * $foot, 2 * $foot, 2 * $foot, 0, 90)
    $p.AddArc($x, $y + $h - 2 * $foot, 2 * $foot, 2 * $foot, 90, 90)
    $p.CloseFigure()
    $p
}

# Luz difusa eliptica: o mesmo papel do modo GLOW do shader.
function Glow($g, [float]$cx, [float]$cy, [float]$rx, [float]$ry, $color) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $p.AddEllipse($cx - $rx, $cy - $ry, 2 * $rx, 2 * $ry)
    $b = New-Object System.Drawing.Drawing2D.PathGradientBrush($p)
    $b.CenterColor = $color
    $b.SurroundColors = @([System.Drawing.Color]::FromArgb(0, $color))
    # Queda suave em vez de linear: sem anel visivel na borda da luz.
    $blend = New-Object System.Drawing.Drawing2D.Blend(4)
    $blend.Factors = [single[]](0, 0.25, 0.65, 1)
    $blend.Positions = [single[]](0, 0.35, 0.7, 1)
    $b.Blend = $blend
    $g.FillPath($b, $p)
    $b.Dispose(); $p.Dispose()
}

function VerticalBrush([float]$y0, [float]$y1, $top, $bottom) {
    $b = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.PointF(0, $y0)), (New-Object System.Drawing.PointF(0, $y1)), $top, $bottom)
    # Espelhar fora da faixa: sem isso o aro "da a volta" e acende a base.
    $b.WrapMode = [System.Drawing.Drawing2D.WrapMode]::TileFlipXY
    $b
}

# Uma lamina de vidro: corpo translucido, aro aceso em cima e apagado embaixo.
function GlassShape($g, $path, [float]$y0, [float]$y1, $tint, [int]$body, [float]$rim) {
    $fill = VerticalBrush $y0 $y1 (Color ([int]($body * 1.6)) $tint) (Color ([int]($body * 0.5)) $tint)
    $g.FillPath($fill, $path)
    $edge = VerticalBrush ($y0 - $rim) ($y1 + $rim) (Color 255 'FFFFFF') (Color 40 'FFFFFF')
    $pen = New-Object System.Drawing.Pen($edge, $rim)
    $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawPath($pen, $path)
    $fill.Dispose(); $edge.Dispose(); $pen.Dispose()
}

function Render([int]$size, [float]$margin) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $k = $size / 1024.0
    $g.ScaleTransform($k, $k)

    $m = $margin
    $tile = RoundRect $m $m (1024 - 2 * $m) (1024 - 2 * $m) (230 - $m * 0.6)

    # Placa: tinta azul-violeta escura, com luz por baixo do vidro.
    $base = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.PointF(0, 0)), (New-Object System.Drawing.PointF(1024, 1024)),
        (Color 255 '1E1650'), (Color 255 '050A18'))
    $g.FillPath($base, $tile)
    $g.SetClip($tile)
    Glow $g 250 220 640 600 (Color 235 '7556FF')
    Glow $g 840 870 600 540 (Color 200 '22BDF0')
    Glow $g 520 600 340 340 (Color 80 'C9B8FF')

    # Portal de tras: lavanda, deslocado para cima e para a direita.
    $back = Arch 430 196 330 560
    GlassShape $g $back 196 756 'B9A6FF' 70 12

    # Portal da frente: vidro claro, com a luz atravessando por dentro.
    $front = Arch 262 300 340 560
    $glowPath = Arch 318 372 228 470
    $light = VerticalBrush 372 842 (Color 255 'EEFBFF') (Color 215 '6F7BFF')
    GlassShape $g $front 300 860 'FFFFFF' 55 16
    $g.FillPath($light, $glowPath)
    Glow $g 432 520 190 250 (Color 160 'FFFFFF')

    # O caminho para frente: o piso de luz que sai do portal.
    $floor = New-Object System.Drawing.Drawing2D.GraphicsPath
    $floor.AddPolygon([System.Drawing.PointF[]]@(
        (New-Object System.Drawing.PointF(318, 846)), (New-Object System.Drawing.PointF(546, 846)),
        (New-Object System.Drawing.PointF(720, 940)), (New-Object System.Drawing.PointF(220, 940))))
    $floorBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.PointF(0, 846)), (New-Object System.Drawing.PointF(0, 940)),
        (Color 150 'B8E9FF'), (Color 0 'B8E9FF'))
    $floorBrush.WrapMode = [System.Drawing.Drawing2D.WrapMode]::TileFlipXY
    $g.FillPath($floorBrush, $floor)

    # Reflexo especular no alto da placa: luz de cima, sem borda dura.
    Glow $g 420 30 820 360 (Color 90 'FFFFFF')
    $g.ResetClip()

    # Aro da placa: aceso em cima, apagado embaixo.
    if ($m -gt 0) {
        $rimBrush = VerticalBrush $m (1024 - $m) (Color 180 'FFFFFF') (Color 25 'FFFFFF')
        $rim = New-Object System.Drawing.Pen($rimBrush, 7)
        $g.DrawPath($rim, $tile)
        $rim.Dispose(); $rimBrush.Dispose()
    }
    $g.Dispose()
    $bmp
}

function PngBytes($bmp) {
    $stream = New-Object System.IO.MemoryStream
    $bmp.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    $bytes = $stream.ToArray()
    $stream.Dispose()
    , $bytes
}

$sizes = 16, 24, 32, 48, 64, 128, 256
$entries = foreach ($size in $sizes) {
    # Os tamanhos pequenos tem margem menor: o emblema precisa ler a 16 px.
    $margin = if ($size -le 32) { 18 } else { 40 }
    $big = Render 1024 $margin
    $small = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.DrawImage($big, 0, 0, $size, $size)
    $g.Dispose(); $big.Dispose()
    [pscustomobject]@{ Size = $size; Data = (PngBytes $small) }
    $small.Dispose()
}

$ico = New-Object System.IO.MemoryStream
$w = New-Object System.IO.BinaryWriter($ico)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$entries.Count)
$offset = 6 + 16 * $entries.Count
foreach ($e in $entries) {
    $dim = if ($e.Size -ge 256) { 0 } else { $e.Size }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$e.Data.Length); $w.Write([uint32]$offset)
    $offset += $e.Data.Length
}
foreach ($e in $entries) { $w.Write($e.Data) }
$w.Flush()
[System.IO.File]::WriteAllBytes((Join-Path $Root 'app.ico'), $ico.ToArray())
$w.Dispose()

# A marca do cabecalho: de ponta a ponta, porque o shader arredonda os cantos.
$brand = Render 1024 0
$brand.Save((Join-Path $Root 'brand.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$brand.Dispose()

# Uma prancha de conferencia, fora do repositorio.
if ($env:VITRINE_ICON_PREVIEW) {
    $sheet = New-Object System.Drawing.Bitmap(1400, 560)
    $g = [System.Drawing.Graphics]::FromImage($sheet)
    $g.Clear((Color 255 '1B1F2A'))
    $x = 20
    foreach ($e in $entries) {
        $img = [System.Drawing.Image]::FromStream((New-Object System.IO.MemoryStream(, $e.Data)))
        $g.DrawImage($img, $x, 280 - $e.Size / 2, $e.Size, $e.Size)
        $x += $e.Size + 30
        $img.Dispose()
    }
    $big = Render 1024 40
    $g.DrawImage($big, 860, 20, 520, 520)
    $big.Dispose()
    $g.Dispose()
    $sheet.Save($env:VITRINE_ICON_PREVIEW, [System.Drawing.Imaging.ImageFormat]::Png)
    $sheet.Dispose()
}
"app.ico: $($entries.Count) tamanhos; brand.png: 1024 px"
