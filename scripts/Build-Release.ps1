param([string]$OutputDirectory = '')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$out = if ($OutputDirectory) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory) } else { Join-Path $root 'release' }
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
$previousJobs = $env:CARGO_BUILD_JOBS
$remap = @(
    "--remap-path-prefix=$env:USERPROFILE=/build",
    "--remap-path-prefix=$($env:USERPROFILE.Replace('\', '/'))=/build",
    "--remap-path-prefix=$root=/source/media-downloader",
    "--remap-path-prefix=$($root.Replace('\', '/'))=/source/media-downloader"
)
$env:CARGO_ENCODED_RUSTFLAGS = (@($previousFlags) + $remap | Where-Object { $_ }) -join [char]31
$env:CARGO_BUILD_JOBS = '2'
Push-Location $root
try {
    & (Join-Path $PSScriptRoot 'Prepare-Engine.ps1')
    npm.cmd exec --yes --package pnpm@10.34.9 -- pnpm install --frozen-lockfile
    if ($LASTEXITCODE -ne 0) { throw 'pnpm install failed' }
    $sources = Join-Path $root 'src-tauri\engine'
    Copy-Item -LiteralPath (Join-Path $root 'node_modules\@fontsource\inter\LICENSE') -Destination (Join-Path $sources 'Inter-OFL.txt') -Force
    Copy-Item -LiteralPath (Join-Path $root 'node_modules\@fontsource\jetbrains-mono\LICENSE') -Destination (Join-Path $sources 'JetBrainsMono-OFL.txt') -Force
    npm.cmd exec --yes --package pnpm@10.34.9 -- pnpm tauri build --bundles nsis -- --locked
    if ($LASTEXITCODE -ne 0) { throw 'Tauri build failed' }

    $target = Join-Path $root 'src-tauri\target\release'
    $version = (Get-Content -LiteralPath (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
    $portable = Join-Path $out "Media Downloader $version Portable"
    New-Item -ItemType Directory -Force -Path $portable | Out-Null
    $app = Join-Path $portable 'Media Downloader.exe'
    Copy-Item -LiteralPath (Join-Path $target 'media-downloader.exe') -Destination $app -Force
    $engine = New-Item -ItemType Directory -Force -Path (Join-Path $portable 'engine')
    $engineFiles = foreach ($name in 'yt-dlp.exe','ffmpeg.exe','ffprobe.exe','deno.exe','FFmpeg-LICENSE.txt','Deno-LICENSE.md','yt-dlp-THIRD_PARTY_LICENSES.txt','Inter-OFL.txt','JetBrainsMono-OFL.txt','THIRD-PARTY.txt') {
        $file = Join-Path $engine.FullName $name
        Copy-Item -LiteralPath (Join-Path $sources $name) -Destination $file -Force
        $file
    }
    $readme = Join-Path $portable 'README.md'
    Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination $readme -Force
    $flag = Join-Path $portable 'portable.flag'
    New-Item -ItemType File -Path $flag -Force | Out-Null
    $setup = Join-Path $target "bundle\nsis\Media Downloader_${version}_x64-setup.exe"
    Copy-Item -LiteralPath $setup -Destination (Join-Path $out "MediaDownloader-$version-win-x64-setup.exe") -Force
    $zip = Join-Path $out "MediaDownloader-$version-win-x64-portable.zip"
    $inputs = @($app, $readme, $flag) + @($engineFiles)
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    if (Test-Path -LiteralPath $zip) { [System.IO.File]::Delete($zip) }
    $writer = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in $inputs) {
            $entry = $file.Substring($portable.Length + 1).Replace('\', '/')
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($writer, $file, $entry) | Out-Null
        }
    } finally { $writer.Dispose() }
    Write-Output "Windows packages: $out"
} finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    $env:CARGO_BUILD_JOBS = $previousJobs
}
