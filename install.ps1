# Run in PowerShell on Windows 10 or 11 with App Installer (winget).
$ErrorActionPreference = 'Stop'
function Install-Dependency([string]$Id, [string]$Overrides = '') {
    $params = @('install', '--exact', '--id', $Id, '--source', 'winget',
        '--accept-package-agreements', '--accept-source-agreements')
    if ($Overrides) { $params += @('--override', $Overrides) }
    & winget @params
    if ($LASTEXITCODE -ne 0) { throw "Could not install $Id. Check the winget output." }
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (!(Test-Path $vswhere) -or !(& $vswhere -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)) {
    Install-Dependency 'Microsoft.VisualStudio.2022.BuildTools' '--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
}
if (!(Test-Path "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe") -and
    !(Test-Path "$env:LOCALAPPDATA\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe")) {
    Install-Dependency 'Microsoft.EdgeWebView2Runtime'
}
$env:Path = "$HOME\.cargo\bin;$env:Path"
if (!(Get-Command rustup -ErrorAction SilentlyContinue)) { Install-Dependency 'Rustlang.Rustup' }
rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal --no-self-update
if ($LASTEXITCODE) { throw 'Rust installation failed.' }

$work = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$dest = "$env:LOCALAPPDATA\Programs\PasteType"
New-Item -Type Directory -Path $work | Out-Null
try {
    Invoke-WebRequest -UseBasicParsing 'https://codeload.github.com/ManWhoIsSus/PasteType/zip/refs/heads/main' -OutFile "$work\src.zip"
    Expand-Archive "$work\src.zip" -DestinationPath $work
    $target = "$env:LOCALAPPDATA\PasteType\target"
    cargo +stable-x86_64-pc-windows-msvc build --manifest-path "$work\PasteType-main\Cargo.toml" --target-dir $target --release --locked
    if ($LASTEXITCODE) { throw 'PasteType build failed.' }
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    Copy-Item "$target\release\pastetype.exe" "$dest\PasteType.exe" -Force
    $programs = [Environment]::GetFolderPath('Programs')
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut("$programs\PasteType.lnk")
    $link.TargetPath = "$dest\PasteType.exe"
    $link.IconLocation = "$dest\PasteType.exe,0"
    $link.WorkingDirectory = $dest
    $link.Save()
    Write-Host 'Open PasteType from the Start menu.'
} finally {
    Remove-Item -Recurse -Force -LiteralPath $work
}
