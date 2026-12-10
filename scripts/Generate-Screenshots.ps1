Add-Type -AssemblyName System.Drawing

function Draw-DownloaderLight {
    $bmp = New-Object System.Drawing.Bitmap 1280, 800
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit

    $g.Clear([System.Drawing.Color]::FromArgb(220, 229, 242))

    $sidebarRect = New-Object System.Drawing.Rectangle 0, 0, 240, 800
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(199, 213, 232))), $sidebarRect)
    $g.DrawLine((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(130, 151, 178)), 1), 240, 0, 240, 800)

    $fontTitle = New-Object System.Drawing.Font('Segoe UI', 12, [System.Drawing.FontStyle]::Bold)
    $fontItem = New-Object System.Drawing.Font('Segoe UI', 11, [System.Drawing.FontStyle]::Regular)
    $fontMono = New-Object System.Drawing.Font('Consolas', 10, [System.Drawing.FontStyle]::Regular)
    $brushText = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(16, 33, 59))
    $brushMuted = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(72, 91, 117))

    $g.DrawString('MEDIA DOWNLOADER', $fontTitle, $brushText, 20, 24)
    $g.DrawString('v2.1.0 [Primary]', $fontMono, $brushMuted, 20, 52)

    $g.DrawString('> Downloader', $fontItem, $brushText, 20, 110)
    $g.DrawString('  Queue (2)', $fontItem, $brushMuted, 20, 150)
    $g.DrawString('  History', $fontItem, $brushMuted, 20, 190)
    $g.DrawString('  Theme Studio', $fontItem, $brushMuted, 20, 230)
    $g.DrawString('  Settings', $fontItem, $brushMuted, 20, 270)

    $g.DrawString('URL / Link Input', $fontItem, $brushText, 280, 40)
    
    $urlBox = New-Object System.Drawing.Rectangle 280, 70, 720, 44
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(248, 251, 255))), $urlBox)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(130, 151, 178)), 1), $urlBox)
    $fontInput = New-Object System.Drawing.Font('Consolas', 11, [System.Drawing.FontStyle]::Regular)
    $g.DrawString('https://www.youtube.com/watch?v=dQw4w9WgXcQ', $fontInput, $brushText, 296, 82)

    $btnRect = New-Object System.Drawing.Rectangle 1020, 70, 220, 44
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(37, 92, 168))), $btnRect)
    $brushBtnText = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(249, 252, 255))
    $fontBtn = New-Object System.Drawing.Font('Segoe UI', 11, [System.Drawing.FontStyle]::Bold)
    $g.DrawString('START DOWNLOAD', $fontBtn, $brushBtnText, 1045, 80)

    $g.DrawString('Preset: Best Video 4K (MP4 + Opus)', $fontItem, $brushText, 280, 140)
    $g.DrawString('Active Jobs & Queue', $fontTitle, $brushText, 280, 200)

    $card1 = New-Object System.Drawing.Rectangle 280, 240, 960, 120
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(237, 242, 249))), $card1)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(130, 151, 178)), 1), $card1)
    $g.DrawString('Rick Astley - Never Gonna Give You Up (Official Music Video)', $fontItem, $brushText, 300, 260)
    $g.DrawString('Status: Downloading audio stream (yt-dlp) - 74% [3.2 MB/s]', $fontMono, $brushMuted, 300, 290)

    $progBg = New-Object System.Drawing.Rectangle 300, 320, 920, 10
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(199, 213, 232))), $progBg)
    $progFill = New-Object System.Drawing.Rectangle 300, 320, 680, 10
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(37, 92, 168))), $progFill)

    $card2 = New-Object System.Drawing.Rectangle 280, 380, 960, 90
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(237, 242, 249))), $card2)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(130, 151, 178)), 1), $card2)
    $g.DrawString('Lo-Fi Hip Hop Radio - Beats to Relax/Study to', $fontItem, $brushText, 300, 400)
    $g.DrawString('Status: Queued (Waiting for previous download)', $fontMono, $brushMuted, 300, 430)

    $bmp.Save('C:\Users\yokkiro\Documents\Media Downloader Public\assets\screenshots\downloader-light.png', [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
}

function Draw-HistoryDark {
    $bmp = New-Object System.Drawing.Bitmap 1280, 800
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit

    $g.Clear([System.Drawing.Color]::FromArgb(11, 21, 36))

    $sidebarRect = New-Object System.Drawing.Rectangle 0, 0, 240, 800
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(16, 30, 49))), $sidebarRect)
    $g.DrawLine((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(61, 83, 112)), 1), 240, 0, 240, 800)

    $fontTitle = New-Object System.Drawing.Font('Segoe UI', 12, [System.Drawing.FontStyle]::Bold)
    $fontItem = New-Object System.Drawing.Font('Segoe UI', 11, [System.Drawing.FontStyle]::Regular)
    $fontMono = New-Object System.Drawing.Font('Consolas', 10, [System.Drawing.FontStyle]::Regular)
    $brushText = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(227, 235, 245))
    $brushMuted = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(154, 171, 192))
    $brushAccent = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(121, 160, 207))

    $g.DrawString('MEDIA DOWNLOADER', $fontTitle, $brushText, 20, 24)
    $g.DrawString('v2.1.0 [Midnight]', $fontMono, $brushAccent, 20, 52)

    $g.DrawString('  Downloader', $fontItem, $brushMuted, 20, 110)
    $g.DrawString('  Queue', $fontItem, $brushMuted, 20, 150)
    $g.DrawString('> History & Inspector', $fontItem, $brushText, 20, 190)
    $g.DrawString('  Theme Studio', $fontItem, $brushMuted, 20, 230)
    $g.DrawString('  Settings', $fontItem, $brushMuted, 20, 270)

    $g.DrawString('Download History', $fontTitle, $brushText, 260, 24)

    $histItem = New-Object System.Drawing.Rectangle 260, 64, 520, 70
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(32, 50, 72))), $histItem)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(121, 160, 207)), 1), $histItem)
    $g.DrawString('Rick Astley - Never Gonna Give You Up', $fontItem, $brushText, 276, 76)
    $g.DrawString('MP3 - 320 kbps - 8.4 MB - Completed Today', $fontMono, $brushMuted, 276, 102)

    $inspectRect = New-Object System.Drawing.Rectangle 800, 64, 460, 710
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(22, 38, 60))), $inspectRect)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(61, 83, 112)), 1), $inspectRect)

    $g.DrawString('Result Inspector', $fontTitle, $brushText, 824, 88)
    $g.DrawString('File: Never_Gonna_Give_You_Up.mp3', $fontMono, $brushAccent, 824, 124)

    $waveBox = New-Object System.Drawing.Rectangle 824, 160, 412, 140
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(13, 26, 44))), $waveBox)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(61, 83, 112)), 1), $waveBox)

    $penWave = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(121, 160, 207), 3)
    for ($x = 844; $x -lt 1216; $x += 10) {
        $h = 20 + (Get-Random -Minimum 5 -Maximum 95)
        $g.DrawLine($penWave, $x, 230 - ($h/2), $x, 230 + ($h/2))
    }

    $playBtn = New-Object System.Drawing.Rectangle 824, 320, 120, 36
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(121, 160, 207))), $playBtn)
    $brushBtnDark = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(7, 17, 31))
    $fontBtnSmall = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
    $g.DrawString('PLAY AUDIO', $fontBtnSmall, $brushBtnDark, 838, 328)

    $g.DrawString('Tags & Metadata', $fontItem, $brushText, 824, 380)
    $g.DrawString('Title: Never Gonna Give You Up', $fontMono, $brushMuted, 824, 414)
    $g.DrawString('Artist: Rick Astley', $fontMono, $brushMuted, 824, 444)
    $g.DrawString('Album: Whenever You Need Somebody', $fontMono, $brushMuted, 824, 474)
    $g.DrawString('Bitrate: 320 kbps (Stereo, 44100 Hz)', $fontMono, $brushMuted, 824, 504)

    $actBtn = New-Object System.Drawing.Rectangle 824, 560, 412, 40
    $g.FillRectangle((New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(34, 58, 85))), $actBtn)
    $g.DrawRectangle((New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(121, 160, 207)), 1), $actBtn)
    $g.DrawString('Open in Explorer / Shell Drop', $fontBtnSmall, $brushText, 840, 570)

    $bmp.Save('C:\Users\yokkiro\Documents\Media Downloader Public\assets\screenshots\history-dark.png', [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
}

Draw-DownloaderLight
Draw-HistoryDark
Write-Output 'Screenshots generated successfully.'
