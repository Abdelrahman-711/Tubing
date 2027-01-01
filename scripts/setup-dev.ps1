$ErrorActionPreference = "Stop"
$TubingDir = Split-Path -Parent $PSScriptRoot
$RepoDir   = Join-Path (Split-Path -Parent $TubingDir) "yt-dlp"
$VenvDir   = Join-Path $TubingDir ".venv"
$PyExe     = Join-Path $VenvDir "Scripts\python.exe"

if (-not (Test-Path (Join-Path $RepoDir "pyproject.toml"))) {
    throw "yt-dlp repository not found at $RepoDir"
}

if (-not (Test-Path $PyExe)) {
    Write-Host "Creating Python virtual environment at $VenvDir..."
    py -3.14 -m venv $VenvDir
}

Write-Host "Installing yt-dlp in editable mode with [default,curl-cffi] dependencies..."
& $PyExe -m pip install --upgrade pip
& $PyExe -m pip install -e "${RepoDir}[default,curl-cffi]"

Write-Host "Verifying yt-dlp invocation..."
& $PyExe -m yt_dlp --version

$dirty = git -C $RepoDir status --porcelain
if ($dirty) {
    Write-Warning "Unexpected status in yt-dlp repo:`n$dirty"
} else {
    Write-Host "yt-dlp repository verified untouched."
}
