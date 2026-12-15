# Welcome and completion dialogs share a narrow illustration rail. Keep the
# right side blank so Windows Installer can lay out high-contrast system text.
Add-Type -AssemblyName System.Drawing
foreach ($size in @(@(493,58,'banner'),@(493,312,'dialog'))) {
    $bmp = [Drawing.Bitmap]::new($size[0],$size[1],[Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.Clear([Drawing.Color]::White)
    $g.SmoothingMode = 'AntiAlias'
    $g.InterpolationMode = 'HighQualityBicubic'
    $icon = [Drawing.Icon]::new("$PWD\RimePilot.ico",128,128)
    $wing = $icon.ToBitmap()
    if ($size[2] -eq 'dialog') {
        $rail = [Drawing.Rectangle]::new(0,0,151,312)
        $shade = [Drawing.Drawing2D.LinearGradientBrush]::new($rail,
            [Drawing.Color]::FromArgb(19,18,26),[Drawing.Color]::FromArgb(65,30,44),70)
        $g.FillRectangle($shade,$rail)
        $shade.Dispose()
        $g.SetClip($rail)
        for ($i=0;$i -lt 24;$i++) {
            $ink = [Drawing.Pen]::new([Drawing.Color]::FromArgb((70 + 5*$i),252,(112 + 4*$i),96),0.8)
            $g.DrawBezier($ink, -2,(213 + 3*$i),60,(236 - $i),110,(162 + 5*$i),154,(185 + 2*$i))
            $ink.Dispose()
        }
        $g.ResetClip()
        $g.DrawImage($wing,30,63,92,92)
        # The setup panel is taller than the standard WiX dialogs.
        # Draw a separate rail at double resolution, including the wing.
        $sidebar = [Drawing.Bitmap]::new(352,774,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
        $panel = [Drawing.Graphics]::FromImage($sidebar)
        $panel.SmoothingMode='AntiAlias'
        $panel.InterpolationMode='HighQualityBicubic'
        $panel.ScaleTransform(2,2)
        $frame = [Drawing.Rectangle]::new(0,0,176,387)
        $shade = [Drawing.Drawing2D.LinearGradientBrush]::new($frame,
            [Drawing.Color]::FromArgb(17,17,29),[Drawing.Color]::FromArgb(76,31,49),68)
        $panel.FillRectangle($shade,$frame)
        $shade.Dispose()
        for ($i=0;$i -lt 36;$i++) {
            $ink = [Drawing.Pen]::new([Drawing.Color]::FromArgb((55+5*$i),255,(108+3*$i),115),0.65)
            $panel.DrawBezier($ink,-2,(252+2*$i),55,(202+4*$i),110,(378-3*$i),180,(222+2*$i))
            $ink.Dispose()
        }
        foreach ($radius in 55,68,81) {
            $ring = [Drawing.Pen]::new([Drawing.Color]::FromArgb(32,255,202,164),0.65)
            $panel.DrawEllipse($ring,(88-$radius),(122-$radius),(2*$radius),(2*$radius))
            $ring.Dispose()
        }
        $largeIcon = [Drawing.Icon]::new("$PWD\RimePilot.ico",256,256)
        $largeWing = $largeIcon.ToBitmap()
        $panel.DrawImage($largeWing,44,78,88,88)
        $largeWing.Dispose()
        $largeIcon.Dispose()
        $panel.Dispose()
        $sidebar.Save("$PWD\rail.bmp",[Drawing.Imaging.ImageFormat]::Bmp)
        $sidebar.Dispose()
    } else {
        $g.DrawImage($wing,435,8,42,42)
        $bar = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(217,85,58))
        $g.FillRectangle($bar,0,0,$bmp.Width,2)
        $bar.Dispose()
    }
    $bmp.Save("$PWD\$($size[2]).bmp",[Drawing.Imaging.ImageFormat]::Bmp)
    $wing.Dispose()
    $icon.Dispose()
    $g.Dispose()
    $bmp.Dispose()
}
