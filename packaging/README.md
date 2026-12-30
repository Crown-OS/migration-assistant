# Build the PC assistants

Run the commands from the CrownOS workspace root on a native runner. Set
`VERSION` to the target OS release number (X.Y.Z), `CROWNOS_PLATFORM` to
`x86_64`, `arm64` or `snapdragon`, and `IMPELLER_CACHE_DIR` to the verified
CrownUI SDK cache. Use ARM64 runners for Snapdragon. Configure
`CROWNOS_CATALOG_PUBLIC_KEY` before the Cargo build. Keep signing keys out
of the checkout and the build artifacts.

```sh
CROWNOS_ASSISTANT_PLATFORM="$CROWNOS_PLATFORM" cargo build --release --locked --manifest-path migration-assistant/Cargo.toml -p migration-assistant
```

The scripts use `CARGO_TARGET_DIR` if it is set. Otherwise, they use
`migration-assistant/target`. Keep each platform and host in its own job.
Upload only the named file from `native/` after the job passes.

## Linux

Install Bash, GNU tar, zstd and binutils. Keep the static Impeller feature
enabled in the Linux build. Run the packaging checks and create the archive.

```sh
bash migration-assistant/packaging/test-linux.sh
bash migration-assistant/packaging/linux.sh
```

The output is `native/migration-linux.tar.zst`. Set `SOURCE_DATE_EPOCH` to the
source timestamp for reproducible archives. It defaults to zero. The
distribution job signs this archive. Extract it and run
`./crownos-migration/migration-assistant` as a regular user.

## Windows

Use PowerShell 7.2 or later. Add Inno Setup 6.3 or later (`ISCC.exe`) and
the Windows SDK [SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)
to PATH. Set `CROWNOS_SIGNING_THUMBPRINT` to the code signing certificate
thumbprint in the runner's `CurrentUser\My` store. For a different RFC 3161
timestamp provider, set `CROWNOS_TIMESTAMP_URL`. The default is DigiCert.

Set `CROWNUI_ANGLE_DIR` to a qualified ANGLE build for this architecture.
Keep `libEGL.dll`, `libGLESv2.dll` and their license (`LICENSE`, `LICENSE.txt`
or `LICENSE.md`) together. The script takes `impeller.dll` and the SDK notice
from the matching `windows_x64` or `windows_arm64` SDK. The first command
uses synthetic files and has no signing step.

```powershell
pwsh -NoProfile -File migration-assistant/packaging/test-windows.ps1
pwsh -NoProfile -File migration-assistant/packaging/windows.ps1
```

The output is `native/migration-windows.exe`. The script checks the machine
type of the assistant and all three DLLs. It signs a copy of the assistant.
[Inno Setup signs the setup program and uninstaller](https://jrsoftware.org/ishelp/topic_setup_signtool.htm).
The script verifies the assistant and setup signatures before it moves
the installer to `native/`. Test the installer and the Start menu shortcut
on the target Windows release. The assistant opens as the logged-in user.
