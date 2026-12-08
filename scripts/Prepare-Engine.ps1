$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$engine = Join-Path $root 'src-tauri\engine'
$expected = @{
    'yt-dlp.exe' = 'ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5'
    'ffmpeg.exe' = 'ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07'
    'ffprobe.exe' = 'df0199f606faa88e9ad192732a7c3987acfb647663534c297772e17730611a08'
    'deno.exe' = '924397800533d3eb0ed0c889b20ad70e18b970d93acD8135bc043f425e528266'
}

function Test-Hash([string]$Path, [string]$Hash) {
    (Test-Path -LiteralPath $Path -PathType Leaf) -and ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ieq $Hash)
}

function Save-Verified([string]$Url, [string]$Path, [string]$Hash) {
    curl.exe --fail --silent --show-error --location --connect-timeout 15 --max-time 300 --output $Path $Url
    if ($LASTEXITCODE -ne 0 -or -not (Test-Hash $Path $Hash)) {
        throw "Download or SHA-256 verification failed: $Url"
    }
}

New-Item -ItemType Directory -Force -Path $engine | Out-Null
$temp = Join-Path ([System.IO.Path]::GetTempPath()) ('media-downloader-build-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null
try {
    $yt = Join-Path $engine 'yt-dlp.exe'
    if (!(Test-Hash $yt $expected['yt-dlp.exe'])) {
        $file = Join-Path $temp 'yt-dlp.exe'
        Save-Verified 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.06/yt-dlp.exe' $file $expected['yt-dlp.exe']
        Move-Item -LiteralPath $file -Destination $yt -Force
    }

    $license = Join-Path $engine 'FFmpeg-LICENSE.txt'
    if (!(Test-Hash (Join-Path $engine 'ffmpeg.exe') $expected['ffmpeg.exe']) -or
        !(Test-Hash (Join-Path $engine 'ffprobe.exe') $expected['ffprobe.exe']) -or !(Test-Path -LiteralPath $license)) {
        $archive = Join-Path $temp 'ffmpeg.7z'
        Save-Verified 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.7z' $archive '835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c'
        $entries = tar.exe -tf $archive | Where-Object { $_ -match '/(bin/(ffmpeg|ffprobe)\.exe|LICENSE(\.txt)?)$' }
        if ($LASTEXITCODE -ne 0 -or @($entries).Count -ne 3) { throw 'Unexpected FFmpeg archive' }
        tar.exe -xf $archive -C $temp @entries
        if ($LASTEXITCODE -ne 0) { throw 'FFmpeg extraction failed' }
        foreach ($entry in $entries) {
            $name = Split-Path -Leaf $entry
            if ($name.StartsWith('LICENSE')) { $name = 'FFmpeg-LICENSE.txt' }
            Move-Item -LiteralPath (Join-Path $temp $entry) -Destination (Join-Path $engine $name) -Force
        }
    }

    $deno = Join-Path $engine 'deno.exe'
    if (!(Test-Hash $deno $expected['deno.exe'])) {
        $zip = Join-Path $temp 'deno.zip'
        Save-Verified 'https://github.com/denoland/deno/releases/download/v2.9.8/deno-x86_64-pc-windows-msvc.zip' $zip 'cba84b26e0df5ae7f74fc66b86a95b866872a86292ebd84fa1e959927edd93bf'
        Expand-Archive -LiteralPath $zip -DestinationPath $temp
        Move-Item -LiteralPath (Join-Path $temp 'deno.exe') -Destination $deno -Force
    }

    foreach ($name in $expected.Keys) {
        if (!(Test-Hash (Join-Path $engine $name) $expected[$name])) { throw "Engine verification failed: $name" }
    }
    foreach ($notice in @(
        @{ Name = 'Deno-LICENSE.md'; Url = 'https://raw.githubusercontent.com/denoland/deno/v2.9.8/LICENSE.md'; Hash = 'f62497fffecc0852960c8d3e6934b9db86d16396e9b604072e923892cae3a588' },
        @{ Name = 'yt-dlp-THIRD_PARTY_LICENSES.txt'; Url = 'https://raw.githubusercontent.com/yt-dlp/yt-dlp/2026.12.06/THIRD_PARTY_LICENSES.txt'; Hash = '510233b06ab5222b087d3384ac82ee3f369fde9991fb71e08175d88b72383584' }
    )) {
        $destination = Join-Path $engine $notice.Name
        if (!(Test-Hash $destination $notice.Hash)) {
            $file = Join-Path $temp $notice.Name
            Save-Verified $notice.Url $file $notice.Hash
            Move-Item -LiteralPath $file -Destination $destination -Force
        }
    }
    @'
FFmpeg 9.1 Essentials
Build: https://github.com/GyanD/codexffmpeg/releases/tag/9.1
Source: https://github.com/FFmpeg/FFmpeg/tree/n9.1

yt-dlp 2026.12.06
Build and source: https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.06

Deno 2.9.8
Build and source: https://github.com/denoland/deno/releases/tag/v2.9.8
'@ | Set-Content -LiteralPath (Join-Path $engine 'THIRD-PARTY.txt') -Encoding Ascii
    Write-Output "Verified engines: $engine"
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force
}
