#Requires -Version 7.2
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/windows-runtime.ps1"

if (-not $IsWindows) { throw 'Run the Windows build on its native Windows host.' }
$architecture = switch -CaseSensitive ($env:CROWNOS_PLATFORM) {
    'x86_64' { 'x64' }
    'arm64' { 'arm64' }
    'snapdragon' { 'arm64' }
    default { throw 'Set CROWNOS_PLATFORM to x86_64, arm64 or snapdragon.' }
}
if ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne $architecture) {
    throw "Use a native $architecture runner."
}
$allowed = if ($architecture -eq 'x64') { 'x64os' } else { 'arm64' }
if ($env:VERSION -notmatch '\A(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z') {
    throw 'Expected VERSION in the form X.Y.Z'
}
$thumbprint = $env:CROWNOS_SIGNING_THUMBPRINT
if ($thumbprint -notmatch '\A[0-9a-fA-F]{40}\z') { throw 'Set CROWNOS_SIGNING_THUMBPRINT.' }
$timestamp = $env:CROWNOS_TIMESTAMP_URL
if (-not $timestamp) { $timestamp = 'http://timestamp.digicert.com' }
if ($timestamp -notmatch '\Ahttps?://[a-zA-Z0-9.-]+(/[a-zA-Z0-9._/-]*)?\z') {
    throw 'Invalid timestamp service URL.'
}
$signTool = (Get-Command signtool.exe -CommandType Application).Source
$compiler = (Get-Command ISCC.exe -CommandType Application).Source
$output = New-Item -ItemType Directory -Force -Path 'native'
$stage = New-Item -ItemType Directory -Path (Join-Path $output.FullName ([guid]::NewGuid()))
try {
    Copy-CrownRuntime $stage.FullName $architecture
    $app = Join-Path $stage.FullName 'migration-assistant.exe'
    & $signTool sign /fd SHA256 /sha1 $thumbprint /tr $timestamp /td SHA256 $app
    if ($LASTEXITCODE) { throw 'Assistant signing failed.' }
    & $signTool verify /pa /tw $app
    if ($LASTEXITCODE) { throw 'Assistant signature verification failed.' }

    # Inno signs the installer, temporary copies and uninstaller with the same certificate.
    $sign = '/SCrownSign=$q{0}$q sign /fd SHA256 /sha1 {1} /tr {2} /td SHA256 $f' -f $signTool, $thumbprint, $timestamp
    & $compiler $sign "/DStage=$($stage.FullName)" "/DAllowed=$allowed" "/DVersion=$env:VERSION" `
        "/O$($stage.FullName)" "$PSScriptRoot/migration.iss"
    if ($LASTEXITCODE) { throw 'Inno Setup build failed.' }
    $setup = Join-Path $stage.FullName 'migration-windows.exe'
    & $signTool verify /pa /tw $setup
    if ($LASTEXITCODE) { throw 'Installer signature verification failed.' }
    Move-Item -LiteralPath $setup -Destination (Join-Path $output.FullName 'migration-windows.exe') -Force
} finally {
    Remove-Item -LiteralPath $stage.FullName -Recurse -Force
}
