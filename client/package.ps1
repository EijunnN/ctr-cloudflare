param(
    [string]$EmulatorSource = "..\vendor\duckstation-netplay\bin\x64",
    [string]$GameSource = "..\assets\ctr-60fps",
    [string]$ReleaseExe = ".\target\release\CTR-Online.exe",
    [string]$ServerUrl = "https://ctr-online-netcode.darwin-sva-97.workers.dev"
)

$ErrorActionPreference = "Stop"
$project = $PSScriptRoot
$staging = Join-Path $project "target\package-staging"
$payload = Join-Path $project "target\ctr-payload.zip"
$dist = Join-Path $project "dist"
$output = Join-Path $dist "CTR-Online.exe"
$emulator = (Resolve-Path (Join-Path $project $EmulatorSource)).Path
$game = (Resolve-Path (Join-Path $project $GameSource)).Path

$controllerSettings = Join-Path $emulator "settings.ini"
$requiredKeyboardSettings = @(
    "Type = DigitalController",
    "Up = Keyboard/Up",
    "Right = Keyboard/Right",
    "Down = Keyboard/Down",
    "Left = Keyboard/Left",
    "Cross = Keyboard/Space",
    "Square = Keyboard/C",
    "Circle = Keyboard/X",
    "R1 = Keyboard/Z",
    "TogglePause = Keyboard/P"
)
$controllerText = Get-Content -LiteralPath $controllerSettings -Raw
foreach ($requiredSetting in $requiredKeyboardSettings) {
    if (-not $controllerText.Contains($requiredSetting)) {
        throw "Falta la configuración obligatoria de teclado: $requiredSetting"
    }
}

$previousServerUrl = $env:CTR_SERVER_URL
try {
    $env:CTR_SERVER_URL = $ServerUrl
    & cargo build --release --manifest-path (Join-Path $project "Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "No se pudo compilar CTR Online" }
}
finally {
    $env:CTR_SERVER_URL = $previousServerUrl
}

$release = (Resolve-Path (Join-Path $project $ReleaseExe)).Path

if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
if (Test-Path -LiteralPath $payload) { Remove-Item -LiteralPath $payload -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $staging "emulator"), (Join-Path $staging "game"), $dist | Out-Null

$runtimeDirectories = @("bios", "gamesettings", "inputprofiles", "memcards", "QtPlugins", "resources", "shaders", "translations")
foreach ($name in $runtimeDirectories) {
    $source = Join-Path $emulator $name
    if (Test-Path -LiteralPath $source) {
        Copy-Item -LiteralPath $source -Destination (Join-Path $staging "emulator\$name") -Recurse -Force
    }
}

$runtimeFiles = @(
    "ctr-host.exe", "ctr-guest.exe", "portable.txt", "qt.conf", "settings.ini",
    "Qt6Concurrent.dll", "Qt6Core.dll", "Qt6Gui.dll", "Qt6Network.dll",
    "Qt6Svg.dll", "Qt6Widgets.dll", "SDL2.dll"
)
foreach ($name in $runtimeFiles) {
    Copy-Item -LiteralPath (Join-Path $emulator $name) -Destination (Join-Path $staging "emulator\$name") -Force
}

Copy-Item -LiteralPath (Join-Path $game "ctr-60fps.bin"), (Join-Path $game "ctr-60fps.cue") -Destination (Join-Path $staging "game") -Force
Compress-Archive -Path (Join-Path $staging "*") -DestinationPath $payload -CompressionLevel Optimal
Copy-Item -LiteralPath $release -Destination $output -Force

$payloadStream = [System.IO.File]::OpenRead($payload)
try {
    $outputStream = [System.IO.File]::Open($output, [System.IO.FileMode]::Append, [System.IO.FileAccess]::Write, [System.IO.FileShare]::None)
    try {
        $payloadStream.CopyTo($outputStream)
        $magic = [System.Text.Encoding]::ASCII.GetBytes("CTRPKG01")
        $length = [System.BitConverter]::GetBytes([UInt64]$payloadStream.Length)
        $outputStream.Write($magic, 0, $magic.Length)
        $outputStream.Write($length, 0, $length.Length)
    }
    finally {
        $outputStream.Dispose()
    }
}
finally {
    $payloadStream.Dispose()
}

$hash = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash
$size = (Get-Item -LiteralPath $output).Length
Write-Output "Created: $output"
Write-Output "Size: $size bytes"
Write-Output "SHA256: $hash"
