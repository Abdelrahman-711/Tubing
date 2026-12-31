$ErrorActionPreference = "Stop"
$TubingDir = Split-Path -Parent $PSScriptRoot
$BinDir    = Join-Path $TubingDir "src-tauri\binaries"
$TmpDir    = Join-Path $TubingDir "build\tool-downloads"

New-Item -ItemType Directory -Force -Path $BinDir | Out-Null
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

# 1. FFmpeg & FFprobe from official yt-dlp/FFmpeg-Builds (with SHA-256 verification)
$ffExe = Join-Path $BinDir "ffmpeg.exe"
$fpExe = Join-Path $BinDir "ffprobe.exe"
if (-not ((Test-Path $ffExe) -and (Test-Path $fpExe))) {
    Write-Host "Fetching latest yt-dlp/FFmpeg-Builds release metadata..."
    $ffZipName = "ffmpeg-master-latest-win64-gpl.zip"
    $ffBase    = "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download"
    $ffZip     = Join-Path $TmpDir $ffZipName
    $ffSums    = Join-Path $TmpDir "ffmpeg-checksums.sha256"

    Invoke-WebRequest -Uri "$ffBase/checksums.sha256" -OutFile $ffSums -UseBasicParsing
    Invoke-WebRequest -Uri "$ffBase/$ffZipName" -OutFile $ffZip -UseBasicParsing

    $expectedLine = Get-Content $ffSums | Where-Object { $_ -match [regex]::Escape($ffZipName) } | Select-Object -First 1
    if ($expectedLine) {
        $expectedHash = ($expectedLine -split '\s+')[0].Trim().ToLower()
        $actualHash   = (Get-FileHash -Algorithm SHA256 $ffZip).Hash.ToLower()
        if ($expectedHash -ne $actualHash) {
            throw "FFmpeg SHA-256 mismatch! Expected $expectedHash, got $actualHash"
        }
        Write-Host "Verified FFmpeg SHA-256: $actualHash"
    }

    $ffExtract = Join-Path $TmpDir "ffmpeg-extract"
    if (Test-Path $ffExtract) { Remove-Item $ffExtract -Recurse -Force }
    Expand-Archive -Path $ffZip -DestinationPath $ffExtract -Force

    $foundFfmpeg  = Get-ChildItem $ffExtract -Recurse -Filter "ffmpeg.exe"  | Select-Object -First 1
    $foundFfprobe = Get-ChildItem $ffExtract -Recurse -Filter "ffprobe.exe" | Select-Object -First 1
    if (-not $foundFfmpeg -or -not $foundFfprobe) {
        throw "ffmpeg.exe or ffprobe.exe missing from archive"
    }
    Copy-Item $foundFfmpeg.FullName  $ffExe -Force
    Copy-Item $foundFfprobe.FullName $fpExe -Force
    Write-Host "Installed ffmpeg.exe and ffprobe.exe to $BinDir"
} else {
    Write-Host "ffmpeg.exe and ffprobe.exe already present in $BinDir"
}

# 2. Deno from official denoland/deno GitHub releases (with SHA-256 verification)
$denoExe = Join-Path $BinDir "deno.exe"
if (-not (Test-Path $denoExe)) {
    Write-Host "Fetching latest denoland/deno release..."
    $denoZipName = "deno-x86_64-pc-windows-msvc.zip"
    $denoBase    = "https://github.com/denoland/deno/releases/latest/download"
    $denoZip     = Join-Path $TmpDir $denoZipName
    $denoSumFile = Join-Path $TmpDir "$denoZipName.sha256sum"

    Invoke-WebRequest -Uri "$denoBase/$denoZipName.sha256sum" -OutFile $denoSumFile -UseBasicParsing
    Invoke-WebRequest -Uri "$denoBase/$denoZipName" -OutFile $denoZip -UseBasicParsing

    $rawSum = (Get-Content $denoSumFile -Raw).Trim()
    if ($rawSum -match '([0-9a-fA-F]{64})') {
        $expectedDeno = $Matches[1].ToLower()
        $actualDeno   = (Get-FileHash -Algorithm SHA256 $denoZip).Hash.ToLower()
        if ($expectedDeno -ne $actualDeno) {
            throw "Deno SHA-256 mismatch! Expected $expectedDeno, got $actualDeno"
        }
        Write-Host "Verified Deno SHA-256: $actualDeno"
    }

    $denoExtract = Join-Path $TmpDir "deno-extract"
    if (Test-Path $denoExtract) { Remove-Item $denoExtract -Recurse -Force }
    Expand-Archive -Path $denoZip -DestinationPath $denoExtract -Force
    Copy-Item (Join-Path $denoExtract "deno.exe") $denoExe -Force
    Write-Host "Installed deno.exe to $BinDir"
} else {
    Write-Host "deno.exe already present in $BinDir"
}

& $ffExe -version | Select-Object -First 1
& $fpExe -version | Select-Object -First 1
& $denoExe --version | Select-Object -First 1
