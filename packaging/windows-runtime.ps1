function Assert-CrownArchitecture([string] $Path, [int] $Machine) {
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($Path))
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) { throw "Missing DOS header in $Path" }
        $reader.BaseStream.Position = 0x3c
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne $Machine) {
            throw "Wrong PE architecture in $Path"
        }
        $reader.BaseStream.Position += 18
        if ($reader.ReadUInt16() -ne 0x20b) { throw "Expected a PE32+ binary in $Path" }
    } finally {
        $reader.Dispose()
    }
}

function Copy-CrownRuntime([string] $Stage, [string] $Architecture) {
    if (-not $env:IMPELLER_CACHE_DIR -or -not $env:CROWNUI_ANGLE_DIR) {
        throw 'Set IMPELLER_CACHE_DIR and CROWNUI_ANGLE_DIR for this runner.'
    }
    $machine = switch ($Architecture) {
        'x64' { 0x8664 }
        'arm64' { 0xaa64 }
        default { throw "Unsupported Windows architecture $Architecture" }
    }
    $target = $env:CARGO_TARGET_DIR
    if (-not $target) { $target = 'migration-assistant/target' }
    $sdk = Join-Path $env:IMPELLER_CACHE_DIR "windows_$Architecture"
    $angle = $env:CROWNUI_ANGLE_DIR
    $files = @(
        (Join-Path $target 'release/migration-assistant.exe')
        (Join-Path $sdk 'lib/impeller.dll')
        (Join-Path $angle 'libEGL.dll')
        (Join-Path $angle 'libGLESv2.dll')
    )
    foreach ($file in $files) {
        $destination = Join-Path $Stage (Split-Path $file -Leaf)
        Copy-Item -LiteralPath $file -Destination $destination
        Assert-CrownArchitecture $destination $machine
    }
    Copy-Item -LiteralPath (Join-Path $sdk 'LICENSE.sdk.md') -Destination $Stage
    foreach ($name in 'LICENSE', 'LICENSE.txt', 'LICENSE.md') {
        $license = Join-Path $angle $name
        if (Test-Path -LiteralPath $license -PathType Leaf) {
            Copy-Item -LiteralPath $license -Destination (Join-Path $Stage 'LICENSE.angle.txt')
            return
        }
    }
    throw "Missing ANGLE license in $angle"
}
