# Gera app\icons\icon.ico (onda quadrada com o pulso que falta em laranja) em 16/24/32/48/64/256 px.
param([string]$Saida = (Join-Path $PSScriptRoot '..\app\icons\icon.ico'))
Add-Type -AssemblyName System.Drawing
$grafite = [Drawing.Color]::FromArgb(0x16, 0x13, 0x1C); $creme = [Drawing.Color]::FromArgb(0xF4, 0xED, 0xE4); $laranja = [Drawing.Color]::FromArgb(0xFF, 0x4F, 0x1F)
function Png([int]$s) {
    $b = New-Object Drawing.Bitmap $s, $s; $g = [Drawing.Graphics]::FromImage($b)
    $g.SmoothingMode = 'None'; $g.Clear([Drawing.Color]::Transparent)
    $r = [Math]::Max(2, [int]($s * 0.18)); $path = New-Object Drawing.Drawing2D.GraphicsPath
    $path.AddArc(0, 0, $r, $r, 180, 90); $path.AddArc($s - $r - 1, 0, $r, $r, 270, 90); $path.AddArc($s - $r - 1, $s - $r - 1, $r, $r, 0, 90); $path.AddArc(0, $s - $r - 1, $r, $r, 90, 90); $path.CloseFigure()
    $g.SmoothingMode = 'AntiAlias'; $g.FillPath((New-Object Drawing.SolidBrush $grafite), $path); $g.SmoothingMode = 'None'
    $u = $s / 16.0; $w = [Math]::Max(1, [int][Math]::Round($u * 1.25))
    $pen = New-Object Drawing.Pen $creme, $w; $pen.LineJoin = 'Miter'
    # traço: baixo-alto-baixo-alto, e o pulso que falta vira bloco laranja
    $y0 = [int](11 * $u); $y1 = [int](5 * $u)
    $pts = @(@(2, $y0), @(4, $y0), @(4, $y1), @(7, $y1), @(7, $y0), @(9, $y0)) | % { New-Object Drawing.Point ([int]($_[0] * $u)), $_[1] }
    $g.DrawLines($pen, [Drawing.Point[]]$pts)
    $g.FillRectangle((New-Object Drawing.SolidBrush $laranja), [int](9.6 * $u), [int]($y0 - $w / 2), [int](2.2 * $u), [Math]::Max($w, [int](1.3 * $u)))
    $g.DrawLine($pen, [int](12.4 * $u), $y0, [int](14 * $u), $y0)
    $ms = New-Object IO.MemoryStream; $b.Save($ms, [Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose(); , $ms.ToArray()
}
$tam = 16, 24, 32, 48, 64, 256; $imgs = $tam | % { , (Png $_) }
$ms = New-Object IO.MemoryStream; $bw = New-Object IO.BinaryWriter $ms
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$tam.Count)
$off = 6 + 16 * $tam.Count
for ($i = 0; $i -lt $tam.Count; $i++) {
    $s = $tam[$i]; $d = $imgs[$i]
    $bw.Write([byte]($(if ($s -ge 256) { 0 } else { $s }))); $bw.Write([byte]($(if ($s -ge 256) { 0 } else { $s }))); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32); $bw.Write([uint32]$d.Length); $bw.Write([uint32]$off); $off += $d.Length
}
foreach ($d in $imgs) { $bw.Write([byte[]]$d) }
$bw.Flush(); New-Item -ItemType Directory -Force (Split-Path $Saida) | Out-Null
[IO.File]::WriteAllBytes($Saida, $ms.ToArray())
[IO.File]::WriteAllBytes((Join-Path (Split-Path $Saida) 'icon-256.png'), $imgs[-1])
"icone: $Saida"
