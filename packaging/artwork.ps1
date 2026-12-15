# Reuse the multi-resolution wing from the application build.
Add-Type -AssemblyName System.Drawing
foreach ($size in @(@(493,58,'banner'),@(493,312,'dialog'))) {
    $bmp = [Drawing.Bitmap]::new($size[0],$size[1],[Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.Clear([Drawing.Color]::FromArgb(249,249,250))
    $g.SmoothingMode = 'AntiAlias'
    $side = if ($size[2] -eq 'dialog') { 102 } else { 42 }
    $icon = [Drawing.Icon]::new("$PWD\RimePilot.ico",128,128)
    $wing = $icon.ToBitmap()
    $g.InterpolationMode = 'HighQualityBicubic'
    $left = if ($side -gt 50) { 29 } else { 435 }
    $g.DrawImage($wing,$left,[int](($bmp.Height-$side)/2),$side,$side)
    $bar = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(202,109,66))
    $g.FillRectangle($bar,0,0,$bmp.Width,3)
    $bmp.Save("$PWD\$($size[2]).bmp",[Drawing.Imaging.ImageFormat]::Bmp)
    $bar.Dispose()
    $wing.Dispose()
    $icon.Dispose()
    $g.Dispose()
    $bmp.Dispose()
}
