# Migration Assistant

Read [README.md](README.md) for launch requirements, user actions and recovery. The native CrownUI wizard starts in `src/main.rs`. The first process uses the desktop user's permissions. The authorized Windows or Linux process verifies a private copy of the selected payload before it offers any disk changes. On macOS the wizard launches the native CrownOS Installer.

## Order of operations

1. `crates/distribution` selects a signed release for the native host and model. Online and offline input must pass the same checks.
2. `src/stage.rs` runs the authorized survey and builds the reviewed plan. Prefer unallocated space. Shrink only supported filesystems.
3. `crates/app` repeats the checks when the user selects **Prepare installation**. It creates the recovery record before a resize or a write to the staging medium. A pending file blocks a new run.
4. `crates/payload` checks the x86-64 EFI kernel and separate initramfs or the AArch64 unified kernel image. Both use an architecture-specific SquashFS path. Copy the files and the shared v2 handoff into `EFI/ArchStage`. Check the hashes on the destination and detach the volume.
5. `crates/nvram` checks the firmware slot and saves the intended entry number before writing it. Verify the entire entry before setting `BootNext`. Never overwrite an existing one-time request. Leave the staging medium in place if a firmware write has an uncertain result.
6. The user chooses when to restart. The live installer validates the handoff against the actual machine, then asks for confirmation again.

`Rollback` can delete only a verified temporary partition from this attempt. It must identify the disk and the partition again. Never grow a host partition or repeat a firmware change automatically.

## Platforms

The `Platform` and `Volume` traits isolate the two UEFI backends. The parser tests for both hosts run on any platform.

| | Windows (`crates/platform-windows`) | Linux (`crates/platform-linux`) |
|---|---|---|
| elevation | token elevation + `SeSystemEnvironmentPrivilege` | `euid == 0` |
| disk model | Storage cmdlets via PowerShell | `lsblk --json --bytes` |
| shrink | `Get-PartitionSupportedSize` + `Resize-Partition` (NTFS) | **btrfs only**: `min-dev-size`, `btrfs filesystem resize`, `sfdisk -N`, `partx --update` |
| staging partition | `New-Partition` + `Format-Volume` | `sfdisk --append`, `partx --add`, `mkfs.fat -F 32` |
| mounting | `mountvol X: /S`, drive-letter access paths | existing mount via `findmnt`, else `mount(2)` under `/run/migration-assistant` |
| firmware vars | efivar (Win32 backend) | efivar (efivarfs) |
| encryption gate | BitLocker (TPM measurements) | LUKS (cannot shrink a mounted encrypted root) |

## Staging and firmware

A dedicated `CROWNSTAGE` volume marks the end of the selected area. Use a shared EFI partition only if it has ample room and the live installer can identify the selected area precisely. The FAT32 file limit applies to both paths.

### Verify the result of `AdjustTokenPrivileges` (`crates/platform-windows/src/privilege.rs`)

It returns `TRUE` even when it assigned nothing; the only signal is
`GetLastError() == ERROR_NOT_ALL_ASSIGNED`. `efivar` neither checks this nor avoids
`unwrap()`, so we enable the privilege ourselves first. Elevation is enforced at
**runtime** (`Platform::require_elevation`), not just by the manifest; `build.rs` treats the
manifest as optional so a machine without `rc.exe`/`windres` can still build.

On Linux, `efivar::system()` panics when efivarfs is empty, so `open_firmware` checks
`/sys/firmware/efi/efivars` first.

### `copytoram=y` unmounts the payload (`crates/nvram/src/cmdline.rs`)

`copytoram=y` is required so the staging partition can be reclaimed, but archiso
*unmounts* `/run/archiso/bootmnt` once the squashfs is in RAM. The cmdline therefore
carries **both** `oobe_file=…` (fast path) and `crownos.stage_partuuid=` + `crownos.oobe=`
(re-mount by PARTUUID). `copytoram_is_always_paired_with_a_partuuid_fallback` exists only
to stop someone removing the fallback.

### Device paths: reuse, don't synthesize (`crates/nvram/src/entry.rs`)

A `HARDDRIVE` node carries the partition GUID **and its start/length in LBAs** — not bytes.
Getting the unit wrong describes a partition far off the disk, and firmware rejects it
silently.

The preferred path reuses a node the firmware itself wrote: any existing `Boot####` whose
node has the **same partition GUID, start, length and number** as the partition holding the kernel (Windows Boot
Manager, GRUB, systemd-boot all point at the ESP). A freshly created staging partition has
no such entry, so its node is synthesized. Never reuse the ESP's node for a kernel staged
on another partition.

`BootOrder` is never touched. Only `BootNext`, which the firmware honours once and deletes.

### PowerShell must be fed via `-EncodedCommand` (`crates/util/src/powershell.rs`)

- `-Command` re-parses the script and mangles quotes, `$` and backticks.
- A temp `.ps1` opens a **TOCTOU window in an elevated process**.

Every script is prefixed with `$ErrorActionPreference = 'Stop'`, without which a failed
`Resize-Partition` lets the rest run and exit zero. Child processes are spawned with
`CREATE_NO_WINDOW` so the GUI does not flash consoles.

`ConvertTo-Json` on a one-element collection emits *the object, not an array*;
`wire::one_or_many` absorbs that.

### GUIDs are parsed, never string-munged (`crates/util/src/serde_uuid.rs`)

Windows reports `{A1B2C3D4-…}`; Linux wants `a1b2c3d4-…`. Both are parsed into
`uuid::Uuid` at the wire boundary, and `Display` gives the Linux form. A braced GUID on a
kernel command line produces a `/dev/disk/by-partuuid/` path that never appears.

### sysfs sectors are 512 bytes (`crates/platform-linux/src/wire.rs`)

`lsblk START` counts 512-byte units whatever the logical sector size; `sfdisk` scripts use
logical sectors. Do not mix them.

## Layout

A cargo workspace: library crates under `crates/`, one binary at the root.
`legacy/` holds the previous xilem program for reference; it is excluded from the
workspace (`exclude = ["legacy"]`) and is never built or edited.

| path | package | responsibility |
|---|---|---|
| `src/main.rs` | `migration-assistant` | native CrownUI wizard, backend selection and startup checks |
| `build.rs`, `res/` | `migration-assistant` | `migration-assistant.rc` + `.manifest` (asInvoker), optional |
| `crates/util` | `migration-util` | pure helpers: byte formatting/alignment, paths, text (`truncate`, `sentence_case`), UTF-16, PowerShell text, GUID parsing; `APP_NAME` |
| `crates/disk` | `migration-disk` | disk/partition model, `DiskId`, `ShrinkPlan` |
| `crates/oobe` | `migration-oobe` | re-export of the shared `install-handoff` schema |
| `crates/payload` | `migration-payload` | payload files and paths, find/verify, copy with progress, FAT32 sizing constants |
| `crates/staging` | `migration-staging` | ESP-vs-partition decision |
| `crates/preflight` | `migration-preflight` | `HostOs`, facts → findings (UEFI / Secure Boot / GPT / encryption / shrinkability / RAM) |
| `crates/platform` | `migration-platform` | the `Platform` and `Volume` traits |
| `crates/platform-windows` | `migration-platform-windows` | the Windows backend |
| `crates/platform-linux` | `migration-platform-linux` | the Linux backend |
| `crates/nvram` | `migration-nvram` | kernel cmdline, device path, `Boot####`, `BootNext` |
| `crates/app` | `migration-app` | `Machine` survey, `Plan` (pure, validated), `execute`, `Rollback`, progress |
| `crates/theme` | `migration-theme` | Figma tokens → `iced::Theme`, Inter, text styles, spacing, accent |
| `crates/widgets` | `migration-widgets` | the `MA/*` Figma components and the wizard chrome (frame, page, footer, glow) |
| `crates/partition-editor` | `migration-partition-editor` | the drag-to-resize partition bar (Iced canvas) |
| `crates/ui` | `migration-ui` | wizard state, update/view, one module per screen, footer, install thread, `run`, Figma scenarios |

### Previous Iced UI for regression tests

The remaining Iced crates exercise the older design. The shipping application uses `src/wizard/` and `src/stage.rs`.

### The partition editor (`crates/partition-editor`)

The Disk Space screen's main control is a to-scale bar of the system partition: used
space, the hatched headroom the current system always keeps, free space, a draggable
handle, CrownOS, and the striped installer slice. A rail underneath shows exactly where
the handle may travel (`min_allocation..=max_allocation`). It is an Iced
`canvas::Program`; the handle eases to each new position. Pointer drag, click-to-jump,
scroll and keyboard all go through `ResizeBounds::snap`, which shares
`migration_util::bytes::snap` with `Machine::snap_allocation`, so every input lands on the
same whole-gigabyte values. Presets and an exact GB field (`size_stepper`) sit beside it;
the field moves the handle while typing whenever the text is a size in range.

Painting is checked by `the_two_sides_of_the_divider_are_painted_differently`, which
renders headless through `iced_test` and samples pixels; set
`MIGRATION_ASSISTANT_RENDER_DIR` to also save that frame as a PNG. The `*_renders` snapshot
tests write the four Figma splits to `target/snapshots/partition-editor/`.

## Iced regression fixtures

Iced 0.14 on the wgpu renderer (tiny-skia as fallback). `migration_ui::run::<P>()` builds
the `iced::application`, surveys the machine in `boot` before the first frame, and opens a
1024×720 window (minimum 760×580) titled `Migration Assistant`.

- **`migration-theme`** holds the design tokens from Figma file `A5U3QqLmbl7DnTkYuHVSy3`,
  page **"Migration Assistant"** (`135:250`): the palette, the `MA/*` text styles (Inter,
  embedded; letter-spacing applied by `TrackedText`), spacing and window sizes, and the
  accent gradient. Nothing is read from disk unless the optional `crownos-config` feature
  is on, in which case the accent follows `appearance.ron`. Changing a token restyles the
  whole UI.
- **`migration-widgets`** builds every `MA/*` component (step progress, callout, stage
  row, change row, legend entry, size stepper, buttons, icons via `blinc_icons`, spinner)
  and the chrome every screen sits in. The backdrop (`chrome/glow.rs`) is a canvas: concentric
  ellipse rings for the horizon, a linear-gradient fade for its 18 px blurred bottom edge
  (Iced has no radial gradient, and the `shader` widget does not render in `iced_test`
  snapshots), arcs, rules and the star, cached in a `canvas::Cache` so it is
  tessellated once per window size.
- **`migration-ui`** owns the wizard: `AppState`, the pure `transition` (tested) behind
  `update`, `view`, and the install thread. The install starts exactly once, on Review → Working,
  runs on its own thread, streams `Update`s back through a channel, and is never aborted.

Snapshot tests in `theme`, `widgets` and `partition-editor` render through `iced_test` and
write PNGs under `target/snapshots/<crate>/`. `migration_ui::scenarios` builds the nineteen
Figma frames as wizard states from fixtures, without touching the host.

## Composability

Each crate is replaceable on its own:

- **A new host OS**: write a crate implementing `migration_platform::Platform` and name it
  as `Host` in `src/main.rs`. Nothing else changes.
- **A different front end** (CLI, another toolkit): depend on `migration-app` (survey,
  plan, execute, rollback, progress `Update`s) and drop `migration-ui`; `app` knows nothing
  about Iced.
- **A different look**: change `migration-theme` tokens; swap `migration-widgets` for
  other components with the same functions.
- **A different size control**: replace `migration-partition-editor`; the UI only needs a
  `partition_editor(bounds, allocation, on_change)` element.
- **Another boot handoff**: `migration-nvram` is the only crate that writes firmware
  variables; `migration-oobe` is the only schema shared with the installer.

## The kernel command line contract

`crates/nvram/src/cmdline.rs` writes this into the boot entry's optional data. It has three
consumers, which is why a parameter can look unused from inside any one repo:

| parameter | consumed by | purpose |
|---|---|---|
| `archisobasedir` | archiso initramfs hook | dir holding `<arch>/airootfs.sfs` |
| `archisodevice` | archiso initramfs hook | `/dev/disk/by-partuuid/…` of the staging medium |
| `copytoram=y` | archiso initramfs hook | squashfs into RAM, so staging can be reclaimed |
| `cow_spacesize` | archiso initramfs hook | writable overlay; the default is too small for `pacstrap` |
| `initrd=` | the kernel's **EFI stub** | x86-64 only. The ARM unified kernel includes its initramfs |
| `crownos.stage=1` | `crownos-installer` | a staged handoff, not a hand-booted ISO |
| `crownos.stage_partuuid` | `crownos-installer` | find the payload after `copytoram` unmounts `bootmnt` |
| `crownos.oobe` | `crownos-installer` | payload path *relative to the staging medium* |
| `oobe_file` | `crownos-installer` | absolute path; valid only while `bootmnt` exists |
| `auto_install` | `crownos-installer` | always false for the staged installation |

If you add a parameter the Linux side must read, add it to
`crownos-installer/src/cmdline.rs` in the same change.

## The oobe.json contract

Edit `../crownos-install-common/crates/install-handoff` for schema changes. Both programs use this crate. New handoffs use version 2 with `host_os`, `platform`, `release_version`, `host_partuuid`, `host_disk_number` and `keep_host`. Version 1 fixtures protect legacy decoding. Do not put credentials on the staging medium.

## Testing

See [README.md](README.md) for the standard tests. Use `cargo test -p migration-app --test staging` for synthetic disk and firmware cases. The real operations require a disposable UEFI VM or approved hardware. Do not test on a user's disk.
