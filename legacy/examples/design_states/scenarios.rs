//! Every state the wizard can show, built as plain values from a typical Windows PC.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use uuid::{Uuid, uuid};
use xilem::WindowId;

use crate::app::{Machine, Preset, Stage, Success, Update};
use crate::disk::{Disk, Partition, PartitionTable, SupportedSize};
use crate::payload::{PayloadFile, PayloadSize, Source};
use crate::platform::{DiskId, HostOs};
use crate::preflight::{self, Encryption, Facts, Firmware, SecureBoot, ShrinkSupport};
use crate::staging::Location;
use crate::ui::state::{AppState, Screen};
use crate::util::bytes::{GIB, MIB, format_bytes};

/// Shown as typed: a Windows drive letter is a legal directory name on the capture host.
const PAYLOAD_DIR: &str = "D:\\CrownOS";
const OS_NAME: &str = "Windows";
const ESP_TYPE: Uuid = uuid!("c12a7328-f81f-11d2-ba4b-00a0c93ec93b");
const NO_PAYLOAD: &str = "no CrownOS installation payload was found. Looked in: \
    C:\\Users\\you\\Downloads\\payload, C:\\Users\\you\\Downloads\\crownos, \
    C:\\Users\\you\\Downloads. Put the CrownOS files next to this program, or start it with the \
    path to them.";

const DISK_BYTES: u64 = 512 * GIB;
const SMALL_ESP_BYTES: u64 = 100 * MIB;
const ROOMY_ESP_BYTES: u64 = 512 * MIB;
const HOST_BYTES: u64 = 476 * GIB;
const HOST_USED_BYTES: u64 = 182 * GIB;
const PAYLOAD: PayloadSize = PayloadSize {
    kernel: 15 * MIB,
    initramfs: 110 * MIB,
    root_image: 1000 * MIB,
};

pub struct Scenario {
    pub slug: &'static str,
    pub state: AppState,
}

pub fn stage_payload(output: &Path) -> Result<Arc<Source>> {
    let root = output.join(PAYLOAD_DIR);
    for file in PayloadFile::ALL {
        let path = root.join(file.iso_path());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, file.name())?;
    }
    std::env::set_current_dir(output)?;
    Ok(Arc::new(Source::from_path(Path::new(PAYLOAD_DIR))?))
}

fn healthy() -> Facts {
    Facts {
        host: HostOs::Windows,
        firmware: Firmware::Uefi,
        secure_boot: SecureBoot::Disabled,
        encryption: Encryption::None,
        shrink_support: ShrinkSupport::Online,
        total_ram_bytes: 16 * GIB,
    }
}

fn machine(esp_size: u64, esp_free: u64, host_size: u64, used: u64, facts: Facts) -> Machine {
    let disk = Disk {
        id: DiskId::default(),
        partition_table: PartitionTable::Gpt,
        guid: Some(uuid!("01234567-89ab-cdef-0123-456789abcdef")),
        size: DISK_BYTES,
        logical_sector_size: 512,
    };
    let esp = Partition {
        number: 1,
        offset: MIB,
        size: esp_size,
        partuuid: Some(uuid!("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")),
        type_guid: Some(ESP_TYPE),
    };
    let reserved = Partition {
        number: 2,
        offset: esp.end(),
        size: 16 * MIB,
        partuuid: Some(uuid!("22222222-3333-4444-5555-666666666666")),
        type_guid: None,
    };
    let host = Partition {
        number: 3,
        offset: reserved.end(),
        size: host_size,
        partuuid: Some(uuid!("11111111-2222-3333-4444-555555555555")),
        type_guid: None,
    };
    let recovery = Partition {
        number: 4,
        offset: host.end(),
        size: 750 * MIB,
        partuuid: Some(uuid!("33333333-4444-5555-6666-777777777777")),
        type_guid: None,
    };
    Machine {
        report: preflight::evaluate(&disk, &host, Some(&esp), &facts),
        disk,
        partitions: vec![esp, reserved, host, recovery],
        host,
        esp,
        supported: SupportedSize {
            min: used,
            max: host_size,
        },
        esp_free,
        payload_size: PAYLOAD,
    }
}

fn typical(facts: Facts) -> Machine {
    machine(
        SMALL_ESP_BYTES,
        60 * MIB,
        HOST_BYTES,
        HOST_USED_BYTES,
        facts,
    )
}

fn blank(screen: Screen) -> AppState {
    AppState {
        os_name: Cow::Borrowed(OS_NAME),
        screen,
        machine: None,
        survey_error: None,
        payload: None,
        allocation: 0,
        allocation_entry: String::new(),
        plan: None,
        plan_error: None,
        progress: Default::default(),
        success: None,
        failure: None,
        window_id: WindowId::next(),
        is_running: true,
    }
}

fn surveyed(screen: Screen, payload: &Arc<Source>, machine: Machine) -> AppState {
    let mut state = blank(Screen::Welcome);
    state.payload = Some(Arc::clone(payload));
    let allocation = machine.default_allocation();
    state.machine = Some(machine);
    state.set_allocation(allocation);
    state.go(screen);
    state
}

fn installing(payload: &Arc<Source>) -> AppState {
    let mut state = surveyed(Screen::Review, payload, typical(healthy()));
    state.go(Screen::Working);
    state
}

fn progress_updates(state: &AppState) -> Vec<Update> {
    let plan = state.plan.as_deref();
    let new_size = plan.map_or(0, |plan| plan.shrink.new_size);
    let freed = plan.map_or(0, |plan| plan.shrink.freed_bytes);
    let staging = match plan.map(|plan| plan.staging.location) {
        Some(Location::Partition { size, .. }) => size,
        _ => 0,
    };
    vec![
        Update::Log("checking the CrownOS files".to_owned()),
        Update::Stage(Stage::Shrinking),
        Update::Log(format!(
            "shrinking the system partition to {}",
            format_bytes(new_size)
        )),
        Update::Log(format!(
            "{} of unallocated space is available",
            format_bytes(freed)
        )),
        Update::Stage(Stage::CreatingStaging),
        Update::Log(format!(
            "creating a {} staging partition",
            format_bytes(staging)
        )),
        Update::Stage(Stage::CopyingPayload),
        Update::Progress {
            stage: Stage::CopyingPayload,
            within: 0.42,
            detail: "472 MB of 1.1 GB — airootfs.sfs".to_owned(),
        },
    ]
}

fn applied(mut state: AppState, updates: Vec<Update>) -> AppState {
    updates.into_iter().for_each(|update| state.apply(update));
    state
}

pub fn all(payload: &Arc<Source>) -> Result<Vec<Scenario>> {
    let scenario = |slug, state| Scenario { slug, state };

    let welcome_error = {
        let mut state = blank(Screen::Welcome);
        state.survey_error = Some(NO_PAYLOAD.to_owned());
        state
    };

    let clean = machine(
        ROOMY_ESP_BYTES,
        2 * GIB,
        HOST_BYTES,
        HOST_USED_BYTES,
        healthy(),
    );
    let noted = typical(Facts {
        encryption: Encryption::Available,
        ..healthy()
    });
    let blocked = typical(Facts {
        secure_boot: SecureBoot::Enabled,
        encryption: Encryption::Active,
        ..healthy()
    });
    let full = machine(SMALL_ESP_BYTES, 60 * MIB, 238 * GIB, 200 * GIB, healthy());

    let custom = {
        let mut state = surveyed(Screen::DiskSpace, payload, typical(healthy()));
        state.set_allocation(160 * GIB);
        state
    };
    let minimum = {
        let mut state = surveyed(Screen::DiskSpace, payload, typical(healthy()));
        state.apply_preset(Preset::Minimum);
        state
    };
    let maximum_roomy = {
        let mut state = surveyed(Screen::DiskSpace, payload, clean.clone());
        state.apply_preset(Preset::Maximum);
        state
    };
    let invalid_entry = {
        let mut state = surveyed(Screen::DiskSpace, payload, typical(healthy()));
        state.edit_allocation_entry("9000".to_owned());
        state
    };

    let review_esp = surveyed(Screen::Review, payload, clean.clone());
    let review_error = {
        let mut unnamed_esp = typical(healthy());
        unnamed_esp.esp.partuuid = None;
        surveyed(Screen::Review, payload, unnamed_esp)
    };

    let starting = applied(
        installing(payload),
        vec![Update::Log("checking the CrownOS files".to_owned())],
    );
    let copying = {
        let state = installing(payload);
        let updates = progress_updates(&state);
        applied(state, updates)
    };
    let done = {
        let state = installing(payload);
        let plan = state.plan.clone().context("the plan was built")?;
        let mut updates = progress_updates(&state);
        updates.push(Update::Finished(Success {
            allocated_bytes: plan.shrink.freed_bytes,
            staged_to: plan.staging_description(),
        }));
        applied(state, updates)
    };
    let failed = {
        let state = installing(payload);
        let mut updates = progress_updates(&state);
        updates.push(Update::Failed {
            message: "could not copy D:\\CrownOS\\arch\\x86_64\\airootfs.sfs to \
                      E:\\EFI\\ArchStage\\x86_64\\airootfs.sfs: The device is not ready. \
                      (os error 21)"
                .to_owned(),
            rolled_back: vec!["removed the temporary partition 5".to_owned()],
        });
        applied(state, updates)
    };
    let failed_early = applied(
        installing(payload),
        vec![Update::Failed {
            message: "Resize-Partition: The size of the extent is less than the minimum of \
                      1MB. Activity ID: {a1b2c3d4-0000-4000-8000-000000000000}"
                .to_owned(),
            rolled_back: Vec::new(),
        }],
    );

    Ok(vec![
        scenario(
            "welcome-ready",
            surveyed(Screen::Welcome, payload, typical(healthy())),
        ),
        scenario("welcome-no-payload", welcome_error),
        scenario("checks-ready", surveyed(Screen::Checks, payload, clean)),
        scenario("checks-notes", surveyed(Screen::Checks, payload, noted)),
        scenario("checks-blocked", surveyed(Screen::Checks, payload, blocked)),
        scenario("checks-no-room", surveyed(Screen::Checks, payload, full)),
        scenario(
            "disk-recommended",
            surveyed(Screen::DiskSpace, payload, typical(healthy())),
        ),
        scenario("disk-custom", custom),
        scenario("disk-minimum", minimum),
        scenario("disk-maximum-roomy-esp", maximum_roomy),
        scenario("disk-invalid-entry", invalid_entry),
        scenario(
            "review-partition",
            surveyed(Screen::Review, payload, typical(healthy())),
        ),
        scenario("review-esp", review_esp),
        scenario("review-error", review_error),
        scenario("install-starting", starting),
        scenario("install-copying", copying),
        scenario("install-done", done),
        scenario("install-failed", failed),
        scenario("install-failed-early", failed_early),
    ])
}
