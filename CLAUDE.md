# migration-assistant

**Migration Assistant** is the first half of a two-stage CrownOS installer. It runs
**on the user's current system — Windows or Linux** — makes room on the disk, stages an
Arch live environment, and writes a one-shot UEFI boot entry so the *next restart* runs
the real installer natively.

It never writes a Linux filesystem. That is the entire point.

## Why the architecture is shaped this way

The naive dual-boot installer shrinks the host partition, creates an ext4 partition and
unpacks a root filesystem into it with a hand-rolled ext4 writer — a filesystem writer
whose bugs are silent and whose failures are unrecoverable.

Instead this program is a **stager**. It does only what the running OS is already good at
(resizing its own volume, copying files to a FAT partition, writing firmware variables)
and hands everything else to a real Linux kernel. The handoff is a single NVRAM variable.

## The flow

```
        ┌──────── Windows or Linux ─────────┐   reboot   ┌──── Linux ────┐
preflight → shrink → stage payload → NVRAM ─┼──────────►│ crownos-      │
                                            │  BootNext  │ installer     │
        └───────────────────────────────────┘            └───────────────┘
```

1. **Preflight** (`migration-preflight`) — refuse early if the machine cannot do this.
2. **Shrink** (`Platform::shrink`) — ask the OS what is possible, clamp, then resize.
3. **Stage** (`migration-staging`, `migration-payload`) — put `vmlinuz`, `initramfs`, `airootfs.sfs` and
   `oobe.json` somewhere the firmware can read.
4. **NVRAM** (`migration-nvram`) — create `Boot####`, verify it, set `BootNext`.
5. **Reboot** — the user is asked; nothing forces it.

### Step ordering is a safety property, not an accident

Steps are ordered by *how bad it is to stop after them*. The NVRAM write is **last**, so
until it happens the machine still boots exactly as before and every earlier failure is
recoverable by doing nothing. The staging medium is released (flushed/unmounted) *before*
the boot entry is written.

`Rollback` (`crates/app/src/rollback.rs`) deletes the staging partition. It deliberately does **not**
grow the host partition back — a second resize of a just-resized volume risks a filesystem
to reclaim space that costs nothing to leave unallocated. A boot entry that fails
verification removes itself inside `nvram::install`.

## Platforms

Everything that touches the OS is behind the `Platform` trait in `migration-platform`
(`crates/platform`, with `Volume` as an associated type). The two backends are separate
crates, `migration-platform-windows` (`pub struct Windows`) and `migration-platform-linux`
(`pub struct Linux`). No library names a backend: `app`, `nvram` and `ui` are generic over
`P: Platform` (`survey::<P>`, `execute::<P>`, `Rollback::run::<P>`, `nvram::open::<P>`,
`migration_ui::run::<P>`). Only the binary (`src/main.rs`) picks one, as `type Host`, by
`cfg(target_os = "linux")` / `cfg(windows)`, and refuses other targets with
`compile_error!`. Each backend has a pure `wire.rs` (script builders, JSON/tool-output
parsing) that compiles on **every** host, so both wire formats are tested wherever
`cargo test` runs.

| | Windows (`crates/platform-windows`) | Linux (`crates/platform-linux`) |
|---|---|---|
| elevation | token elevation + `SeSystemEnvironmentPrivilege` | `euid == 0` |
| disk model | Storage cmdlets via PowerShell | `lsblk --json --bytes` |
| shrink | `Get-PartitionSupportedSize` + `Resize-Partition` (NTFS) | **btrfs only**: `min-dev-size`, `btrfs filesystem resize`, `sfdisk -N`, `partx --update` |
| staging partition | `New-Partition` + `Format-Volume` | `sfdisk --append`, `partx --add`, `mkfs.fat -F 32` |
| mounting | `mountvol X: /S`, drive-letter access paths | existing mount via `findmnt`, else `mount(2)` under `/run/migration-assistant` |
| `.iso` payload argument | refused: mount it in Explorer, pass the drive | `mount -o ro,loop` under `/run/migration-assistant/image` |
| firmware vars | efivar (Win32 backend) | efivar (efivarfs) |
| encryption gate | BitLocker (TPM measurements) | LUKS (cannot shrink a mounted encrypted root) |

Linux hosts need util-linux ≥ 2.38 (for `lsblk START`), `btrfs-progs` and `dosfstools`.
A running root on ext4, xfs, LVM or LUKS cannot be shrunk while mounted; preflight blocks
with `ShrinkSupport::Unsupported` and tells the user to shrink from a live USB.

The binary's startup order is fixed: `require_elevation`, `adopt_invoking_desktop` (before
any other thread starts), `enable_firmware_access`, then `migration_ui::run::<Host>()`.
Any error goes to `Platform::report_fatal` and the process exits non-zero.

## The hard-won details

These are the things that were non-obvious and are easy to regress.

### The ESP is too small (`crates/staging`)

A Windows ESP is ~100 MB with 30–70 MB free; the payload is ~1.1 GB (the *initramfs alone*
is ~110 MB). So:

- **ESP staging** is the opportunistic path, used only when the ESP has room.
- **A dedicated FAT32 `CROWNSTAGE` partition**, carved from the space just freed, is the
  common path.

`StagingPlan::decide` chooses, and it is pure so every branch is tested. The partition sits
at the **end** of the freed region: root then lands adjacent to the host partition, and
reclaiming staging later gives space back next to root.

### `AdjustTokenPrivileges` lies (`crates/platform-windows/src/privilege.rs`)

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
node has the **same partition GUID** as the partition holding the kernel (Windows Boot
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
| `src/main.rs` | `migration-assistant` | elevation gate, picks the backend, hands off to `migration-ui` |
| `build.rs`, `res/` | `migration-assistant` | `migration-assistant.rc` + `.manifest` (requireAdministrator), optional |
| `crates/util` | `migration-util` | pure helpers: byte formatting/alignment, paths, text (`truncate`, `sentence_case`), UTF-16, PowerShell text, GUID parsing; `APP_NAME` |
| `crates/disk` | `migration-disk` | disk/partition model, `DiskId`, `ShrinkPlan` |
| `crates/oobe` | `migration-oobe` | the handoff schema — **mirrored in `crownos-installer`** |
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

## The user interface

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
| `initrd=` | the kernel's **EFI stub** | backslashed — resolved by firmware, not Linux |
| `crownos.stage=1` | `crownos-installer` | a staged handoff, not a hand-booted ISO |
| `crownos.stage_partuuid` | `crownos-installer` | find the payload after `copytoram` unmounts `bootmnt` |
| `crownos.oobe` | `crownos-installer` | payload path *relative to the staging medium* |
| `oobe_file` | `crownos-installer` | absolute path; valid only while `bootmnt` exists |
| `auto_install` | `crownos-installer` | skip the on-Linux confirmation |

If you add a parameter the Linux side must read, add it to
`crownos-installer/src/cmdline.rs` in the same change.

## The oobe.json contract

`crates/oobe/src/lib.rs` is **duplicated** in `crownos-installer/src/oobe.rs`; `crates/oobe/tests/oobe_mirror.rs`
diffs their declarations. `SwapPlan` carries `#[rustfmt::skip]` to keep its declaration
lines identical to the mirror. **Change the schema in both places and update both golden
tests.**

The field names `windows_partuuid`, `windows_disk_number` and `keep_windows` predate Linux
hosts; they carry the *host* system partition whichever OS it is. Renaming them is a schema
change for both repos.

- **No credentials, ever.** The payload lands on FAT32, readable by any OS on the machine.
- **Newer schemas are refused, older accepted.**

## Building and testing

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --target x86_64-pc-windows-gnu -- -D warnings   # Windows backend, from Linux
cargo test --workspace --no-fail-fast
cargo build                                                             # cargo build --release on the target OS
cargo run -p migration-ui --example design_states -- target/design-states
```

`cargo test` runs all pure logic on any host, including both backends' wire parsing.
`clippy --target x86_64-pc-windows-gnu` needs no MinGW linker.

The `design_states` example renders every Figma scenario in `migration_ui::scenarios` to
`<out-dir>/<frame>-<renderer>.png` (e.g. `diskspace-custom-size-wgpu.png`). Compare them
with the frames on Figma page `135:250` after any UI change.

`cargo run` as an unprivileged user exits non-zero with the elevation message and opens
no window.

**Accepted failure:** `crates/oobe/tests/oobe_mirror.rs`
(`the_schema_mirror_has_not_drifted`) fails while `crownos-installer/src/oobe.rs` has
drifted from `crates/oobe/src/lib.rs`; it skips when the sibling checkout is absent. To
reconcile, read the "Only in …" lists the failure prints, change the schema in both repos
so their declarations match, bump `SCHEMA_VERSION` if the change is not backward
compatible, and update the golden tests on both sides (`the_json_shape_is_pinned` here).

### What is not tested

Everything that touches real hardware: resizing, partition creation, mounting and firmware
writes. Those need a VM with UEFI firmware and a disk you are willing to lose. **Use a VM
with a snapshot.**

## Deliberate non-goals

- **No downloading.** `crates/payload/src/source.rs` finds a payload locally; an unverified staged
  kernel is one an attacker chose that the firmware then runs before the host OS.
- **No MBR support.** No partition GUIDs to point a boot entry at.
- **No Secure Boot support.** Preflight blocks and tells the user to disable it.
- **No encrypted-volume handling.** BitLocker and LUKS are detected and blocked.
- **No offline shrinking on Linux.** Only filesystems that shrink while mounted (btrfs).
