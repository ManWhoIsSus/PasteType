# Run in PowerShell on Windows 10 or 11 with App Installer (winget).
# Set $env:PASTETYPE_TOOLCHAIN to 'msvc' or 'gnu' to force a build toolchain (default: auto).
param([switch]$LocalBuild)

$ErrorActionPreference = 'Stop'
$basePath = $env:Path
$winLibsBin = $null

function Refresh-Path {
    $parts = @(
        $winLibsBin,
        "$HOME\.cargo\bin",
        [Environment]::GetEnvironmentVariable('Path', 'User'),
        [Environment]::GetEnvironmentVariable('Path', 'Machine'),
        $basePath
    ) | Where-Object { $_ }
    $env:Path = $parts -join ';'
}

function Find-WinLibsBin {
    $pkgRoot = "$env:LOCALAPPDATA\Microsoft\WinGet\Packages"
    if (!(Test-Path $pkgRoot)) { return $null }
    foreach ($dir in (Get-ChildItem -Path $pkgRoot -Directory -Filter 'BrechtSanders.WinLibs*' -ErrorAction SilentlyContinue)) {
        $bin = Join-Path $dir.FullName 'mingw64\bin'
        if (Test-Path (Join-Path $bin 'windres.exe')) { return $bin }
    }
    return $null
}

function Install-Dependency([string]$Id, [string]$Overrides = '') {
    $params = @('install', '--exact', '--id', $Id, '--source', 'winget',
        '--accept-package-agreements', '--accept-source-agreements')
    if ($Overrides) { $params += @('--override', $Overrides) }
    & winget @params
    if ($LASTEXITCODE -ne 0) { throw "Could not install $Id. Check the winget output." }
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$hasVc = (Test-Path $vswhere) -and [bool](& $vswhere -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
$hasSdk = Test-Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\rc.exe"
$hasMsvc = $hasVc -and $hasSdk

$mode = if ($env:PASTETYPE_TOOLCHAIN) { $env:PASTETYPE_TOOLCHAIN.ToLowerInvariant() } else { 'auto' }
if ($mode -notin @('auto', 'msvc', 'gnu')) {
    throw "Unsupported PASTETYPE_TOOLCHAIN '$mode'. Use 'auto', 'msvc', or 'gnu'."
}
$useMsvc = ($mode -eq 'msvc') -or ($mode -eq 'auto' -and $hasMsvc)

if ($useMsvc) {
    if (!$hasMsvc) {
        $components = '--wait --passive --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.26100'
        $setup = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\setup.exe"
        $existing = if (Test-Path $vswhere) { & $vswhere -products '*' -latest -property installationPath | Select-Object -First 1 } else { $null }
        if ($existing -and (Test-Path $setup)) {
            $proc = Start-Process -FilePath $setup -ArgumentList "modify --installPath `"$existing`" $components" -Wait -PassThru
            if ($proc.ExitCode -ne 0) { throw 'Visual Studio Build Tools update failed.' }
        } else {
            Install-Dependency 'Microsoft.VisualStudio.2022.BuildTools' $components
        }
    }
    $rustToolchain = 'stable-x86_64-pc-windows-msvc'
} else {
    $winLibsBin = Find-WinLibsBin
    Refresh-Path
    if (!(Get-Command windres -ErrorAction SilentlyContinue) -or !(Get-Command gcc -ErrorAction SilentlyContinue)) {
        Install-Dependency 'BrechtSanders.WinLibs.POSIX.MSVCRT'
        $winLibsBin = Find-WinLibsBin
        Refresh-Path
        if (!(Get-Command windres -ErrorAction SilentlyContinue) -or !(Get-Command gcc -ErrorAction SilentlyContinue)) {
            throw 'MinGW toolchain (gcc/windres) was installed but not found on PATH. Open a new PowerShell window and re-run.'
        }
    }
    $rustToolchain = 'stable-x86_64-pc-windows-gnu'
}

if (!(Test-Path "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe") -and
    !(Test-Path "$env:LOCALAPPDATA\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe")) {
    Install-Dependency 'Microsoft.EdgeWebView2Runtime'
}

Refresh-Path
if (!(Get-Command rustup -ErrorAction SilentlyContinue)) {
    Install-Dependency 'Rustlang.Rustup'
    Refresh-Path
}
rustup toolchain install $rustToolchain --profile minimal --no-self-update
if ($LASTEXITCODE) { throw 'Rust installation failed.' }

$work = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$dest = "$env:LOCALAPPDATA\Programs\PasteType"
New-Item -Type Directory -Path $work | Out-Null
try {
    if ($LocalBuild) {
        $source = $PSScriptRoot
    } else {
        Invoke-WebRequest -UseBasicParsing 'https://codeload.github.com/ManWhoIsSus/PasteType/zip/refs/heads/main' -OutFile "$work\src.zip"
        Expand-Archive "$work\src.zip" -DestinationPath $work
        $source = "$work\PasteType-main"
    }
    $target = "$env:LOCALAPPDATA\PasteType\target"
    cargo "+$rustToolchain" build --manifest-path "$source\Cargo.toml" --target-dir $target --release --locked
    if ($LASTEXITCODE) { throw 'PasteType build failed.' }
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    Copy-Item "$target\release\pastetype.exe" "$dest\PasteType.exe" -Force
    $loaderDll = "$target\release\WebView2Loader.dll"
    if (!$useMsvc) {
        if (!(Test-Path $loaderDll)) {
            $foundDll = Get-ChildItem -Path "$target\release\build" -Filter 'WebView2Loader.dll' -Recurse -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -like '*webview2-com-sys*\out\x64\WebView2Loader.dll' } |
                Select-Object -First 1
            if ($foundDll) { $loaderDll = $foundDll.FullName }
        }
        if (!(Test-Path $loaderDll)) { throw 'WebView2Loader.dll was not produced by the GNU build.' }
        Copy-Item $loaderDll "$dest\WebView2Loader.dll" -Force
    } else {
        Remove-Item "$dest\WebView2Loader.dll" -Force -ErrorAction SilentlyContinue
    }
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
