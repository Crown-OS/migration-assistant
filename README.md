# CrownOS Migration Assistant

Start the native application as your normal desktop user. Save a backup of your files and keep recovery media available. Keep the computer connected to power. You can cancel the review before you select **Prepare installation**.

## Select a build

| Host | Native assistant | Installation files |
| --- | --- | --- |
| Windows or Linux on x86-64 | x86-64 for your operating system | x86-64 kernel, initramfs and SquashFS |
| Windows or Linux on ARM64 | ARM64 for your operating system | AArch64 unified kernel image and SquashFS for your model |
| Windows or Linux on Snapdragon | ARM64 for your operating system | Snapdragon files for the exact supported model |
| macOS on Apple silicon or Intel | Native macOS build | The signed CrownOS Installer application handles the Mac installation |

The catalog controls which releases and models you can select. An architecture match alone does not qualify an ARM computer. The assistant rejects emulated builds. No 32-bit build is available. A preview needs an explicit `--preview` argument. That option keeps all signature and hardware checks.

## Before you launch

- **Windows** needs a graphical session, User Account Control, Windows PowerShell, the Storage cmdlets, CIM access to the BitLocker status, and permission to access firmware variables. Start `migration-assistant.exe` normally. Approve the system dialog when the assistant asks to inspect storage. The system partition must use NTFS for an online resize.
- **Linux** needs a Wayland desktop, a polkit authentication agent, `/usr/bin/pkexec`, writable efivarfs and a working udev service. Install util-linux with `lsblk`, `sfdisk`, `partx` and `findmnt`. Install dosfstools for `mkfs.fat` and provide `udevadm`. Install btrfs-progs if you need an online resize. Only a directly mounted single-device Btrfs root can shrink. Other supported filesystems need sufficient unallocated space. Start `migration-assistant` in your desktop session.
- **macOS** needs the signed CrownOS Installer application with bundle ID `org.crownos.installer`. The native installer controls Mac storage changes.
- **Windows and Linux** need UEFI, a GPT system disk and one identifiable FAT EFI System Partition on that disk. The assistant stops on active Secure Boot, active BitLocker protection, a LUKS root, unknown protection state, a pending one-time boot or an unresolved recovery record. Keep space for the download, an independent verified copy and the staging files. Each FAT32 file must be smaller than 4 GiB. The memory check requires at least 4 GiB and at least 2 GiB above the sum of the payload sizes.

## Start the assistant

`src/main.rs` starts the CrownUI wizard in `src/wizard/`. Select **Check compatibility**. The assistant selects the release for your computer and shows its size and any restrictions. Select **Download** to get the signed release files. To use an offline folder on Windows or Linux, start the app with `--offline FOLDER`. The folder must include `catalog.json`, `catalog.sig` and the payload files at their exact relative catalog paths.

An extracted image alone cannot authorize disk changes. `crates/distribution` verifies the catalog with the build's public key, checks the catalog sequence, detects the host and checks the selected file sizes and SHA-256 digests. The download runs in the user session. The cache is under `crownos/migration` in the user's local cache directory.

Select **Continue** to authorize the storage checks. The Windows launcher uses UAC. The Linux launcher uses polkit. Both start the same executable with its internal `--stage` argument. The authorized process repeats hardware detection and catalog verification. It copies the exact payload to a private directory and checks each file again. `src/stage.rs` then opens the disk review. Authorization alone cannot start a resize.

## Review the disk and prepare the installation

1. Select the space for CrownOS. The assistant prefers a suitable unallocated region on the system disk. Otherwise it checks how much the operating system can release while retaining 20 GiB above its reported minimum. It reserves at least 24 GiB for the installation, plus space for any temporary partition.
2. Select **Review changes**. Check the disk, the host size and the installer location. A dedicated FAT32 partition has the label `CROWNSTAGE`. Its position marks the end of the selected region. The shared EFI partition can hold the installer when there is sufficient room and the unallocated area is unambiguous.
3. Select **Prepare installation**. The assistant checks the payload, preflight results and partition table again. It records the plan before it makes any disk change. It verifies the resulting partition identities and geometry, the copied files and `EFI/ArchStage/oobe.json`. It reads back the new firmware entry before setting `BootNext`. It preserves `BootOrder`.
4. Select **Restart now** or **Restart later**. Review the target again in the live installer. The version 2 handoff always requires confirmation and preserves your current system. The live installer reserves a separate CrownOS EFI partition inside the selected allocation. It collects your account details there.

## If preparation stops

Keep the recovery record and any remaining staging files. A new attempt will stop while the record exists, including after a successful boot request. Do not repeat a resize or delete a partition based on its number or label alone.

| Host | Recovery record |
| --- | --- |
| Linux | `/var/lib/crownos/migration/pending.jsonl` |
| Windows | `<Windows directory>\CrownOS\Migration\pending.jsonl` |

An administrator can compare the first record with the actual disk GUID, host and EFI partition GUIDs and byte ranges. Each subsequent line records an operation that started or a result that the assistant verified. A missing result does not establish whether a change took effect.

- After `resize_started`, check both filesystem and partition sizes. The assistant never grows the host filesystem automatically.
- After `create_started` or `copy_started`, match the recorded extent and partition identifier to the actual disk. Before a firmware write, automatic cleanup can remove only the new, detached partition if the complete disk layout still matches.
- After `boot_write_started`, compare the recorded slot with `Boot####` and `BootNext`. Keep the target available until you have resolved any pending boot. A firmware write can succeed even if a later read fails.
- After `boot_scheduled`, confirm the boot and installation outcome. If the record is incomplete or unreadable, investigate the disk and firmware first. Only an administrator who has reconciled the actual state should archive the record to a different name. Archiving it allows a new review.

## Build and test

Use sibling checkouts of `crownui`, `crownos-config` and `crownos-install-common` in the CrownOS workspace. The release build must set `CROWNOS_CATALOG_PUBLIC_KEY` with the authorized public key at compile time. A build without that key refuses release verification. Keep private signing keys out of the desktop build.

```sh
cargo test --locked -p migration-app -p migration-nvram -p migration-oobe -p migration-payload -p migration-platform-linux -p migration-platform-windows -p migration-preflight -p migration-staging
cargo test --locked -p migration-ui
cargo build --locked --release -p migration-assistant
```

`crates/app/tests/staging.rs` uses a synthetic partition table, temporary directories and in-memory firmware variables. The Iced tests cover the previous UI. The production wizard uses CrownUI. A cross-target build checks compilation only. Validate real firmware, boot behavior, disk changes and recovery in a disposable UEFI VM or an approved test machine before you release a hardware profile.
