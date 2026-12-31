$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$hostExe = Join-Path $root 'dist\soundcloud-rpc.exe'
$extensionDir = Join-Path $root 'extension'
$output = Join-Path $root 'dist\SoundCloud-RPC-Setup.exe'
$icon = Join-Path $PSScriptRoot 'app.ico'
$manifest = Join-Path $PSScriptRoot 'app.manifest'

if (-not (Test-Path $csc)) {
    throw "C# compiler not found: $csc"
}
if (-not (Test-Path $hostExe)) {
    throw "Host binary not found: $hostExe. Build the companion first (cargo build --release) and copy it to dist."
}
if (-not (Test-Path $extensionDir)) {
    throw "Extension folder not found: $extensionDir"
}

$temp = Join-Path ([IO.Path]::GetTempPath()) ('sc-rpc-setup-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null

try {
    $zip = Join-Path $temp 'extension.zip'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($extensionDir, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)

    $sources = @(Get-ChildItem $PSScriptRoot -Filter '*.cs' | Sort-Object Name | ForEach-Object { $_.FullName })
    $cscArgs = @(
        '/nologo'
        '/target:winexe'
        '/platform:x64'
        '/optimize+'
        '/debug-'
        "/out:$output"
        '/reference:System.dll'
        '/reference:System.Drawing.dll'
        '/reference:System.Windows.Forms.dll'
        '/reference:System.IO.Compression.dll'
        '/reference:System.IO.Compression.FileSystem.dll'
        "/win32icon:$icon"
        "/win32manifest:$manifest"
        "/resource:$hostExe,payload.host.exe"
        "/resource:$zip,payload.extension.zip"
    ) + $sources

    & $csc @cscArgs
    if ($LASTEXITCODE -ne 0) {
        throw "csc failed with exit code $LASTEXITCODE"
    }
}
finally {
    Remove-Item -Recurse -Force $temp -ErrorAction SilentlyContinue
}

$file = Get-Item $output
$hash = (Get-FileHash $output -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host ("Built {0} ({1} bytes)" -f $file.FullName, $file.Length)
Write-Host ("SHA256 {0}" -f $hash)
