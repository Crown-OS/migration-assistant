//! The handoff payload (`oobe.json`): everything the Linux side needs to finish the install.
//!
//! This file is duplicated on purpose. `crownos-installer/src/oobe.rs` carries the same
//! declarations and the same golden test. That copy reads the file and this copy writes it.
//! Both copies carry the same [`SCHEMA_VERSION`], and `tests/oobe_mirror.rs` compares their
//! declarations to keep them in step. When you change the schema, change it in both places
//! and update both golden tests.
//!
//! The file is JSON, not RON, because initramfs shells and recovery scripts can read JSON. It
//! never carries a credential: it is on FAT32, and each OS on the machine can read it.

use serde::{Deserialize, Serialize};

/// Bumped on any backward-incompatible change. Newer payloads are refused, older accepted.
pub const SCHEMA_VERSION: u32 = 1;

/// Used by the Linux mirror; kept so both copies declare the same items.
#[allow(dead_code)]
pub const FILE_NAME: &str = "oobe.json";

// --- MARK: Root ---

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Oobe {
    pub schema_version: u32,
    /// Writer name and version; diagnostic only.
    pub generated_by: String,
    /// Diagnostic only: clocks are often wrong.
    pub generated_at_unix: u64,
    pub install: Install,
    pub target: Target,
    pub staging: Staging,
    /// Pre-filled account details; `None` means the Linux installer asks. Never a password.
    pub user: Option<UserAccount>,
    pub locale: Locale,
}

impl Oobe {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_supported(&self) -> bool {
        self.schema_version <= SCHEMA_VERSION
    }
}

// --- MARK: Install ---

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Install {
    /// Skip the confirmation on the Linux side.
    pub auto_install: bool,
    /// What the user chose; the region actually freed is [`Target::expected_free_bytes`].
    pub allocated_bytes: u64,
    pub swap: SwapPlan,
    /// Whether the existing operating system is preserved; always written explicitly.
    pub keep_windows: bool,
    /// Whether to set up on-device AI acceleration. Absent in payloads written
    /// before the option existed, which means it was never offered.
    #[serde(default, skip_serializing_if = "AiFeatures::is_disabled")]
    pub ai_features: AiFeatures,
    /// How much AI the user chose. Absent in payloads written before the
    /// level existed: then [`ai_features`](Self::ai_features) decides it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_level: Option<AiLevel>,
    /// Whether Wine is set up on the new system's first boot that is online.
    /// Absent in payloads written before the option existed.
    #[serde(default, skip_serializing_if = "WindowsApps::is_disabled")]
    pub windows_apps: WindowsApps,
    /// The web browser to install and make the default. Absent in payloads
    /// written before the choice existed, which means Chromium.
    #[serde(default, skip_serializing_if = "Browser::is_default")]
    pub browser: Browser,
    /// The developer tools to install after the first boot. Absent when none
    /// were chosen.
    #[serde(default, skip_serializing_if = "DeveloperTools::is_none")]
    pub developer_tools: DeveloperTools,
    /// Whether to set up Android apps. Absent in payloads written before the
    /// option existed, which means it was never offered.
    #[serde(default, skip_serializing_if = "AndroidApps::is_disabled")]
    pub android_apps: AndroidApps,
}

/// Whether the hardware-accelerated AI stack is installed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiFeatures {
    #[default]
    Disabled,
    Enabled,
}

impl AiFeatures {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// How much AI the installed system gets, least first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiLevel {
    /// Written as `off`.
    #[default]
    Off,
    /// Written as `minimal`.
    Minimal,
    /// Written as `advanced`.
    Advanced,
}

/// Whether Windows programs run on the installed system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowsApps {
    #[default]
    Disabled,
    Enabled,
}

impl WindowsApps {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// Whether Android apps run on the installed system, and from which image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidApps {
    #[default]
    Disabled,
    /// `google_play` picks the image that ships Google Play.
    Enabled { google_play: bool },
}

impl AndroidApps {
    fn is_disabled(&self) -> bool {
        *self == Self::Disabled
    }
}

/// The web browser the installed system uses. Only Chromium is on the live
/// image; the others download after the first boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Browser {
    /// Written as `brave`.
    Brave,
    /// Written as `chrome`.
    Chrome,
    /// Written as `chromium`.
    #[default]
    Chromium,
    /// Written as `firefox`.
    Firefox,
}

impl Browser {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The developer tools the installed system downloads after the first boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeveloperTools {
    pub claude_code: bool,
    pub codex: bool,
    pub cursor: bool,
}

impl DeveloperTools {
    fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
#[rustfmt::skip]
pub enum SwapPlan {
    None,
    /// A swapfile, resizable later without touching a shared partition table.
    File { size_bytes: u64 },
    Partition { size_bytes: u64 },
}

// --- MARK: Target ---

/// The target disk, named only by GPT GUIDs: the same 16 bytes to every OS and the firmware.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    /// Lowercase, unbraced PARTUUID of the ESP; the anchor that locates the target disk.
    pub esp_partuuid: String,
    pub esp_size_bytes: u64,
    /// PARTUUID of the shrunk system partition (Windows or Linux); the installer's denylist.
    pub windows_partuuid: String,
    /// Diagnostic cross-check only.
    pub disk_guid: Option<String>,
    /// The host's disk number where it has one; diagnostic only.
    pub windows_disk_number: u32,
    /// Where the freed region should start; a mismatch is reported, never partitioned blind.
    pub expected_free_start_bytes: u64,
    pub expected_free_bytes: u64,
    /// 512 or 4096.
    pub logical_sector_size: u32,
}

// --- MARK: Staging ---

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Staging {
    pub kind: StagingKind,
    /// PARTUUID of the medium holding the payload; equals the ESP's for [`StagingKind::Esp`].
    pub partuuid: String,
    /// Forward-slashed `archisobasedir`, e.g. `"EFI/ArchStage"`.
    pub base_dir: String,
    /// Only ever true for a partition this program created; never for the ESP.
    pub reclaim_after_install: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StagingKind {
    Esp,
    Partition,
}

// --- MARK: User ---

/// Account details collected up front. Deliberately has no password field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserAccount {
    pub username: String,
    pub full_name: Option<String>,
    pub hostname: String,
    pub autologin: bool,
}

// --- MARK: Locale ---

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Locale {
    /// glibc locale, e.g. `"en_US.UTF-8"`.
    pub locale: String,
    /// Console keymap, e.g. `"us"`.
    pub keymap: String,
    /// tzdata zone, e.g. `"Europe/Berlin"`.
    pub timezone: String,
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            locale: "en_US.UTF-8".to_owned(),
            keymap: "us".to_owned(),
            timezone: "UTC".to_owned(),
        }
    }
}

// --- MARK: Serialization ---

impl Oobe {
    /// Pretty-printed with a trailing newline; humans read this file in recovery shells.
    pub fn to_json(&self) -> serde_json::Result<String> {
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        Ok(json)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Oobe {
        Oobe {
            schema_version: SCHEMA_VERSION,
            generated_by: "migration-assistant 0.1.0".to_owned(),
            generated_at_unix: 1_756_000_000,
            install: Install {
                auto_install: false,
                allocated_bytes: 128 * 1024 * 1024 * 1024,
                swap: SwapPlan::File {
                    size_bytes: 8 * 1024 * 1024 * 1024,
                },
                keep_windows: true,
                ai_features: AiFeatures::Disabled,
                ai_level: None,
                windows_apps: WindowsApps::Disabled,
                browser: Browser::Chromium,
                developer_tools: DeveloperTools::default(),
                android_apps: AndroidApps::Disabled,
            },
            target: Target {
                esp_partuuid: "0fc63daf-8483-4772-8e79-3d69d8477de4".to_owned(),
                esp_size_bytes: 260 * 1024 * 1024,
                windows_partuuid: "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7".to_owned(),
                disk_guid: Some("01234567-89ab-cdef-0123-456789abcdef".to_owned()),
                windows_disk_number: 0,
                expected_free_start_bytes: 400 * 1024 * 1024 * 1024,
                expected_free_bytes: 128 * 1024 * 1024 * 1024,
                logical_sector_size: 512,
            },
            staging: Staging {
                kind: StagingKind::Partition,
                partuuid: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".to_owned(),
                base_dir: "EFI/ArchStage".to_owned(),
                reclaim_after_install: true,
            },
            user: Some(UserAccount {
                username: "crown".to_owned(),
                full_name: Some("Crown User".to_owned()),
                hostname: "crownos".to_owned(),
                autologin: false,
            }),
            locale: Locale {
                locale: "en_US.UTF-8".to_owned(),
                keymap: "us".to_owned(),
                timezone: "Europe/Berlin".to_owned(),
            },
        }
    }

    fn round_trip(oobe: &Oobe) -> Option<Oobe> {
        oobe.to_json()
            .ok()
            .and_then(|json| Oobe::from_json(&json).ok())
    }

    #[test]
    fn round_trips_with_and_without_a_user() {
        let mut original = sample();
        assert_eq!(round_trip(&original).as_ref(), Some(&original));
        original.user = None;
        assert_eq!(round_trip(&original).as_ref(), Some(&original));
    }

    /// Every root is btrfs and the base distribution is fixed. A payload written
    /// while the choices existed still names them, and they are read and ignored.
    #[test]
    fn a_payload_that_still_names_a_root_filesystem_is_read() {
        let mut json: serde_json::Value =
            serde_json::from_str(&sample().to_json().expect("serialize")).expect("valid json");
        json["install"]["root_filesystem"] = "ext4".into();
        json["install"]["distro"] = "debian".into();
        let parsed: Oobe = serde_json::from_value(json).expect("deserialize");
        assert_eq!(parsed, sample());
    }

    #[test]
    fn a_browser_and_developer_tools_round_trip() {
        let mut original = sample();
        original.install.browser = Browser::Firefox;
        original.install.developer_tools.codex = true;
        let json = original.to_json().expect("serialize");
        assert!(json.contains(r#""browser": "firefox""#), "{json}");
        assert!(json.contains(r#""developer_tools""#), "{json}");
        assert_eq!(Oobe::from_json(&json).expect("deserialize"), original);
        for (browser, wire_name) in [
            (Browser::Brave, r#""brave""#),
            (Browser::Chrome, r#""chrome""#),
            (Browser::Chromium, r#""chromium""#),
            (Browser::Firefox, r#""firefox""#),
        ] {
            assert_eq!(
                serde_json::to_string(&browser).expect("serialize"),
                wire_name
            );
        }
    }

    #[test]
    fn an_ai_level_round_trips() {
        let mut original = sample();
        original.install.ai_features = AiFeatures::Enabled;
        original.install.ai_level = Some(AiLevel::Advanced);
        let json = original.to_json().expect("serialize");
        assert!(json.contains(r#""ai_level": "advanced""#), "{json}");
        assert_eq!(Oobe::from_json(&json).expect("deserialize"), original);
    }

    /// Disabled is left out, so the golden shape below is a payload from before
    /// the option existed; enabled names the image.
    #[test]
    fn android_apps_are_written_only_when_chosen() {
        let mut original = sample();
        original.install.android_apps = AndroidApps::Enabled { google_play: true };
        let json: serde_json::Value =
            serde_json::from_str(&original.to_json().expect("serialize")).expect("valid json");
        assert_eq!(
            json["install"]["android_apps"],
            serde_json::json!({ "enabled": { "google_play": true } })
        );
        let parsed: Oobe = serde_json::from_value(json).expect("deserialize");
        assert_eq!(parsed, original);
    }

    #[test]
    fn only_known_schema_versions_are_supported() {
        let mut oobe = sample();
        assert!(oobe.is_supported());
        oobe.schema_version = SCHEMA_VERSION + 1;
        assert!(!oobe.is_supported());
        oobe.schema_version = 0;
        assert!(oobe.is_supported());
    }

    /// The cross-repo contract: `crownos-installer` pins the same shape.
    #[test]
    fn the_json_shape_is_pinned() {
        let json = sample().to_json().expect("serialize");
        let got: serde_json::Value = serde_json::from_str(&json).expect("valid json");
        let want: serde_json::Value = serde_json::from_str(GOLDEN).expect("valid golden json");
        assert_eq!(got, want, "the on-disk shape of oobe.json changed");
    }

    const GOLDEN: &str = r#"{
      "schema_version": 1,
      "generated_by": "migration-assistant 0.1.0",
      "generated_at_unix": 1756000000,
      "install": {
        "auto_install": false,
        "allocated_bytes": 137438953472,
        "swap": { "kind": "file", "size_bytes": 8589934592 },
        "keep_windows": true
      },
      "target": {
        "esp_partuuid": "0fc63daf-8483-4772-8e79-3d69d8477de4",
        "esp_size_bytes": 272629760,
        "windows_partuuid": "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7",
        "disk_guid": "01234567-89ab-cdef-0123-456789abcdef",
        "windows_disk_number": 0,
        "expected_free_start_bytes": 429496729600,
        "expected_free_bytes": 137438953472,
        "logical_sector_size": 512
      },
      "staging": {
        "kind": "partition",
        "partuuid": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        "base_dir": "EFI/ArchStage",
        "reclaim_after_install": true
      },
      "user": {
        "username": "crown",
        "full_name": "Crown User",
        "hostname": "crownos",
        "autologin": false
      },
      "locale": {
        "locale": "en_US.UTF-8",
        "keymap": "us",
        "timezone": "Europe/Berlin"
      }
    }"#;

    #[test]
    fn no_credential_fields_are_serialized() {
        let json = sample().to_json().expect("serialize").to_lowercase();
        for forbidden in ["password", "passwd", "secret", "hash", "credential"] {
            assert!(
                !json.contains(forbidden),
                "oobe.json must not carry a {forbidden} field"
            );
        }
    }
}
