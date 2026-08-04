param(
    [Parameter(Mandatory = $true)]
    [string]$ExePath,

    [string]$ProjectRoot = (Split-Path $PSScriptRoot -Parent),

    [switch]$Force
)

$ErrorActionPreference = "Stop"
$packageMagic = [System.Text.Encoding]::ASCII.GetBytes("CTRPKG01")
$footerSize = 16L
$executable = (Resolve-Path -LiteralPath $ExePath).Path
$project = [System.IO.Path]::GetFullPath($ProjectRoot)
$temporary = Join-Path ([System.IO.Path]::GetTempPath()) ("ctr-online-import-" + [guid]::NewGuid().ToString("N"))
$payloadZip = Join-Path $temporary "payload.zip"
$extracted = Join-Path $temporary "payload"

function Copy-PayloadDirectory {
    param(
        [Parameter(Mandatory = $true)] [string]$Source,
        [Parameter(Mandatory = $true)] [string]$Destination
    )

    if ((Test-Path -LiteralPath $Destination) -and -not $Force) {
        $existing = Get-ChildItem -LiteralPath $Destination -Force -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($existing) {
            throw "El destino ya contiene archivos: $Destination. Usa -Force para actualizarlo."
        }
    }

    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    Get-ChildItem -LiteralPath $Source -Force | Copy-Item -Destination $Destination -Recurse -Force
}

try {
    New-Item -ItemType Directory -Path $temporary, $extracted -Force | Out-Null

    $input = [System.IO.File]::OpenRead($executable)
    try {
        if ($input.Length -lt $footerSize) {
            throw "El archivo no contiene un paquete CTR Online."
        }

        [void]$input.Seek(-$footerSize, [System.IO.SeekOrigin]::End)
        $magic = New-Object byte[] 8
        if ($input.Read($magic, 0, $magic.Length) -ne $magic.Length -or
            [System.Text.Encoding]::ASCII.GetString($magic) -ne [System.Text.Encoding]::ASCII.GetString($packageMagic)) {
            throw "No se encontró el footer CTRPKG01. Usa el CTR.exe autocontenido generado por este proyecto."
        }

        $lengthBytes = New-Object byte[] 8
        if ($input.Read($lengthBytes, 0, $lengthBytes.Length) -ne $lengthBytes.Length) {
            throw "No se pudo leer el tamaño del paquete."
        }
        $payloadLength = [System.BitConverter]::ToUInt64($lengthBytes, 0)
        if ($payloadLength -gt [uint64]($input.Length - $footerSize)) {
            throw "El ejecutable está incompleto o dañado."
        }

        $payloadStart = $input.Length - $footerSize - [int64]$payloadLength
        [void]$input.Seek($payloadStart, [System.IO.SeekOrigin]::Begin)
        $output = [System.IO.File]::Create($payloadZip)
        try {
            $remaining = [uint64]$payloadLength
            $buffer = New-Object byte[] (1024 * 1024)
            while ($remaining -gt 0) {
                $requested = [int][System.Math]::Min([uint64]$buffer.Length, $remaining)
                $read = $input.Read($buffer, 0, $requested)
                if ($read -le 0) {
                    throw "El ejecutable terminó antes de completar el paquete."
                }
                $output.Write($buffer, 0, $read)
                $remaining -= [uint64]$read
            }
        }
        finally {
            $output.Dispose()
        }
    }
    finally {
        $input.Dispose()
    }

    Expand-Archive -LiteralPath $payloadZip -DestinationPath $extracted -Force

    $required = @(
        "game\ctr-60fps.bin",
        "game\ctr-60fps.cue",
        "emulator\settings.ini",
        "emulator\bios\scph5501.bin",
        "emulator\ctr-host.exe",
        "emulator\ctr-guest.exe"
    )
    foreach ($relative in $required) {
        $path = Join-Path $extracted $relative
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "El paquete no contiene el archivo obligatorio: $relative"
        }
    }

    $gameDestination = Join-Path $project "assets\ctr-60fps"
    $emulatorDestination = Join-Path $project "vendor\duckstation-netplay\bin\x64"
    Copy-PayloadDirectory -Source (Join-Path $extracted "game") -Destination $gameDestination
    Copy-PayloadDirectory -Source (Join-Path $extracted "emulator") -Destination $emulatorDestination

    $gameHash = (Get-FileHash -LiteralPath (Join-Path $gameDestination "ctr-60fps.bin") -Algorithm SHA256).Hash
    $biosHash = (Get-FileHash -LiteralPath (Join-Path $emulatorDestination "bios\scph5501.bin") -Algorithm SHA256).Hash
    Write-Output "Entorno local preparado correctamente."
    Write-Output "Juego: $gameDestination"
    Write-Output "Emulador: $emulatorDestination"
    Write-Output "SHA256 juego: $gameHash"
    Write-Output "SHA256 BIOS: $biosHash"
    Write-Output "Estos archivos están ignorados por Git y no deben subirse al repositorio."
}
finally {
    if (Test-Path -LiteralPath $temporary) {
        $resolvedTemporary = [System.IO.Path]::GetFullPath($temporary)
        $resolvedTempRoot = [System.IO.Path]::GetFullPath([System.IO.Path]::GetTempPath())
        if ($resolvedTemporary.StartsWith($resolvedTempRoot, [System.StringComparison]::OrdinalIgnoreCase) -and
            (Split-Path $resolvedTemporary -Leaf).StartsWith("ctr-online-import-")) {
            Remove-Item -LiteralPath $resolvedTemporary -Recurse -Force
        }
    }
}
