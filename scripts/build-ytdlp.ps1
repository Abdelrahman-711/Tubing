$ErrorActionPreference = "Stop"
$TubingDir = Split-Path -Parent $PSScriptRoot
$RepoDir   = Join-Path (Split-Path -Parent $TubingDir) "yt-dlp"
$BuildRoot = Join-Path $TubingDir "build"
$SrcCopy   = Join-Path $BuildRoot "yt-dlp-src"
$BuildVenv = Join-Path $BuildRoot "yt-dlp-venv"
$BinDir    = Join-Path $TubingDir "src-tauri\binaries"

New-Item -ItemType Directory -Force -Path $BuildRoot | Out-Null
New-Item -ItemType Directory -Force -Path $BinDir | Out-Null

if (Test-Path $SrcCopy) {
    Remove-Item $SrcCopy -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $SrcCopy | Out-Null

Write-Host "Exporting clean snapshot of $RepoDir to $SrcCopy (leaving repo untouched)..."
$tarFile = Join-Path $BuildRoot "yt-dlp-head.tar"
git -C $RepoDir archive --format=tar -o $tarFile HEAD
tar.exe -xf $tarFile -C $SrcCopy
Remove-Item $tarFile -Force

$PyExe = Join-Path $BuildVenv "Scripts\python.exe"
if (-not (Test-Path $PyExe)) {
    Write-Host "Creating isolated build virtual environment at $BuildVenv..."
    py -3.14 -m venv $BuildVenv
}

Push-Location $SrcCopy
try {
    Write-Host "Running official README build steps (including curl-cffi TLS impersonation)..."
    & $PyExe -m pip install --upgrade pip
    & $PyExe devscripts/install_deps.py --include pyinstaller --include curl-cffi
    & $PyExe devscripts/make_lazy_extractors.py
    & $PyExe -m bundle.pyinstaller

    $BuiltExe = Join-Path $SrcCopy "dist\yt-dlp.exe"
    if (-not (Test-Path $BuiltExe)) {
        throw "Expected standalone executable not found at $BuiltExe"
    }
    $TargetExe = Join-Path $BinDir "yt-dlp.exe"
    Copy-Item $BuiltExe $TargetExe -Force
    Write-Host "Built standalone yt-dlp.exe -> $TargetExe"
    & $TargetExe --version
} finally {
    Pop-Location
}

$dirty = git -C $RepoDir status --porcelain
if ($dirty) {
    throw "yt-dlp repo became dirty: $dirty"
}
Write-Host "Verified original yt-dlp repository is 100% clean."
