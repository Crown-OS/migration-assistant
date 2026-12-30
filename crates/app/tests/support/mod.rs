//! No test opens a real disk, mounts a volume or accesses firmware.
mod firmware;
use anyhow::{Context, Result, bail, ensure};
use efivar::VarManager;
use migration_disk::{Disk, HostDisk, Partition, ShrinkPlan, SupportedSize, fixtures};
use migration_payload::Source;
use migration_platform::{HostOs, Platform, Volume};
use migration_preflight::{Facts, ShrinkSupport};
use migration_util::bytes::{GIB, MIB};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
use uuid::uuid;

pub struct State {
    pub layout: HostDisk,
    pub free: bool,
    pub resized: usize,
    pub new_stage: Option<Partition>,
    pub stop_after_resize: bool,
    pub no_space: bool,
    pub esp_free: u64,
    pub stuck: bool,
    pub boot_readback_error: bool,
    pub firmware: HashMap<String, Vec<u8>>,
    root: PathBuf,
}

impl State {
    fn new(root: PathBuf, free: bool) -> Self {
        let disk = fixtures::gpt_disk();
        let esp = fixtures::esp(260 * MIB);
        let host = fixtures::host_partition(if free {
            360 * GIB
        } else {
            disk.size - 301 * MIB
        });
        Self {
            layout: HostDisk {
                disk,
                partitions: vec![esp, host],
                esp,
                host,
            },
            root,
            free,
            resized: 0,
            new_stage: None,
            stop_after_resize: false,
            no_space: false,
            esp_free: 1,
            stuck: false,
            boot_readback_error: false,
            firmware: HashMap::from([("BootOrder".to_owned(), vec![0, 0])]),
        }
    }
}

thread_local! {
    static STATE:RefCell<State>=RefCell::new(State::new(PathBuf::new(),false));
}

pub fn with_state<T>(action: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(action)
}

pub fn prepare(free: bool) -> Result<(tempfile::TempDir, Source)> {
    let root = tempfile::tempdir()?;
    with_state(|state| *state = State::new(root.path().to_owned(), free));
    fs::create_dir(root.path().join("esp"))?;
    fs::create_dir(root.path().join("stage"))?;
    let mut kernel = vec![0; 64];
    kernel[..2].copy_from_slice(b"MZ");
    kernel[60] = 64;
    kernel.extend_from_slice(b"PE\0\0");
    let mut files = Vec::new();
    let mut add = |name: &str, bytes: &[u8]| -> Result<()> {
        let path = root.path().join(name);
        fs::create_dir_all(path.parent().context("missing test directory")?)?;
        fs::write(path, bytes)?;
        files.push((
            name.to_owned(),
            bytes.len() as u64,
            format!("{:x}", Sha256::digest(bytes)),
        ));
        Ok(())
    };
    let target = if cfg!(target_arch = "aarch64") {
        kernel.extend_from_slice(&0xaa64u16.to_le_bytes());
        add("crownos/boot/aarch64/crownos.efi", &kernel)?;
        add("crownos/aarch64/airootfs.sfs", b"hsqs fake")?;
        "arm64"
    } else {
        kernel.extend_from_slice(&0x8664u16.to_le_bytes());
        add("crownos/boot/x86_64/vmlinuz-linux", &kernel)?;
        add("crownos/boot/x86_64/initramfs-linux.img", b"initrd")?;
        add("crownos/x86_64/airootfs.sfs", b"hsqs fake")?;
        "x86_64"
    };
    let payload = Source::verified(root.path(), target, "0.6.0", files)?;
    Ok((root, payload))
}

pub struct Fake;
pub struct Folder(PathBuf);

impl Volume for Folder {
    fn root(&self) -> &Path {
        &self.0
    }
    fn release(self) -> Result<()> {
        ensure!(
            !self.0.ends_with("stage") || !with_state(|s| s.stuck),
            "Volume still mounted"
        );
        Ok(())
    }
}

impl Platform for Fake {
    type Volume = Folder;
    fn os_name() -> Cow<'static, str> {
        "Test".into()
    }
    fn journal_path() -> Result<PathBuf> {
        Ok(with_state(|s| s.root.join("pending.jsonl")))
    }
    fn require_elevation() -> Result<()> {
        Ok(())
    }
    fn enable_firmware_access() -> Result<()> {
        Ok(())
    }
    fn open_firmware() -> Result<Box<dyn VarManager>> {
        Ok(Box::new(firmware::Memory))
    }
    fn locate_host() -> Result<HostDisk> {
        Ok(with_state(|s| s.layout.clone()))
    }
    fn partitions(_: &Disk) -> Result<Vec<Partition>> {
        Ok(Self::locate_host()?.partitions)
    }
    fn supported_size(_: &Disk, host: &Partition) -> Result<SupportedSize> {
        ensure!(
            !with_state(|s| s.free),
            "A free region should never probe a resize."
        );
        Ok(SupportedSize {
            min: 100 * GIB,
            max: host.size,
        })
    }
    fn facts(_: &Disk, _: &Partition) -> Result<Facts> {
        Ok(if with_state(|s| s.free) {
            Facts {
                shrink_support: ShrinkSupport::Unsupported("ext4".into()),
                ..Facts::healthy(HostOs::Linux)
            }
        } else {
            Facts::healthy(HostOs::Windows)
        })
    }
    fn check_helpers(_: bool, _: bool) -> Result<()> {
        Ok(())
    }
    fn free_space(path: &Path) -> Result<u64> {
        Ok(if path.ends_with("esp") {
            with_state(|s| s.esp_free)
        } else if with_state(|s| s.no_space) {
            1
        } else {
            with_state(|s| s.new_stage.map_or(0, |partition| partition.size - MIB))
        })
    }
    fn shrink(_: &Disk, host: &Partition, plan: &ShrinkPlan) -> Result<()> {
        with_state(|s| {
            ensure!(!s.free && *host == s.layout.host, "Unexpected resize");
            s.resized += 1;
            s.layout.host.size = plan.new_size;
            s.layout.partitions[1] = s.layout.host;
            ensure!(!s.stop_after_resize, "Interrupted after resize");
            Ok(())
        })
    }
    fn mount_esp(_: &Partition) -> Result<Self::Volume> {
        Ok(Folder(with_state(|s| s.root.join("esp"))))
    }
    fn mount_image(_: &Path) -> Result<Self::Volume> {
        bail!("unexpected image mount")
    }
    fn create_staging(_: &Disk, offset: u64, size: u64) -> Result<(Partition, Self::Volume)> {
        let partition = Partition {
            number: 4,
            offset,
            size,
            type_guid: Some(uuid!("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7")),
            partuuid: Some(uuid!("11111111-bbbb-cccc-dddd-eeeeeeeeeeee")),
        };
        with_state(|s| {
            ensure!(s.new_stage.is_none(), "Duplicate temporary partition");
            s.new_stage = Some(partition);
            s.layout.partitions.push(partition);
            Ok((partition, Folder(s.root.join("stage"))))
        })
    }
    fn delete_partition(disk: &Disk, part: &Partition) -> Result<()> {
        let number = part.number;
        with_state(|s| {
            ensure!(
                *disk == s.layout.disk && s.new_stage == Some(*part),
                "Unexpected removal"
            );
            s.layout.partitions.retain(|p| p.number != number);
            s.new_stage = None;
            Ok(())
        })
    }
    fn restart() -> Result<()> {
        bail!("unexpected reboot")
    }
}
