#Requires -Version 7.2
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/windows-runtime.ps1"
$errors = $null
$null = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot/windows.ps1", [ref]$null, [ref]$errors)
if ($errors) { throw $errors[0] }

function Write-Fixture([string] $Path, [int] $Machine) {
    $null = New-Item -ItemType Directory -Force -Path (Split-Path $Path)
    $bytes = [byte[]]::new(160)
    $bytes[0] = 0x4d
    $bytes[1] = 0x5a
    $bytes[60] = 64
    $bytes[64] = 0x50
    $bytes[65] = 0x45
    [BitConverter]::GetBytes([uint16]$Machine).CopyTo($bytes, 68)
    $bytes[88] = 0x0b
    $bytes[89] = 2
    [IO.File]::WriteAllBytes($Path, $bytes)
}

$root = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
$env:CARGO_TARGET_DIR = Join-Path $root 'cargo target'
$env:IMPELLER_CACHE_DIR = Join-Path $root 'sdk'
$env:CROWNUI_ANGLE_DIR = Join-Path $root 'angle'
try {
    foreach ($arch in 'arm64', 'x64') {
        $machine = if ($arch -eq 'arm64') { 0xaa64 } else { 0x8664 }
        $stage = (New-Item -ItemType Directory -Path "$root/$arch").FullName
        $sdk = Join-Path $env:IMPELLER_CACHE_DIR "windows_$arch"
        Write-Fixture "$env:CARGO_TARGET_DIR/release/migration-assistant.exe" $machine
        Write-Fixture "$sdk/lib/impeller.dll" $machine
        Write-Fixture "$env:CROWNUI_ANGLE_DIR/libEGL.dll" $machine
        Write-Fixture "$env:CROWNUI_ANGLE_DIR/libGLESv2.dll" $machine
        Set-Content -Path "$env:CROWNUI_ANGLE_DIR/LICENSE" -Value 'fixture'
        Set-Content -Path "$sdk/LICENSE.sdk.md" -Value 'fixture'
        Copy-CrownRuntime $stage $arch
        $files = @(Get-ChildItem -LiteralPath $stage -File)
        if ($files.Count -ne 6) { throw 'Wrong number of runtime files.' }
        $template = Get-Content -Raw -Path "$PSScriptRoot/migration.iss"
        foreach ($file in $files) {
            if (-not $template.Contains(('Source: "{0}"' -f $file.Name))) { throw "Missing $file in Inno Setup" }
        }
        Write-Fixture "$env:CROWNUI_ANGLE_DIR/libEGL.dll" 0x14c
        try {
            Copy-CrownRuntime $stage $arch
            throw 'Accepted foreign architecture'
        } catch {
            if ($_.Exception.Message -notlike 'Wrong PE architecture*') { throw }
        }
    }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
Write-Output 'Windows packaging checks passed.'
