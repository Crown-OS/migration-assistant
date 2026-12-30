use migration_oobe::Oobe;

#[test]
fn existing_v1_files_require_live_confirmation() -> Result<(), Box<dyn std::error::Error>> {
    for json in [
        GOLDEN.to_owned(),
        GOLDEN.replace(r#""auto_install": false"#, r#""auto_install": true"#),
    ] {
        let handoff = Oobe::from_json(&json)?;
        assert_eq!(handoff.platform, "x86_64");
        assert!(handoff.install.keep_windows);
        assert!(!handoff.install.auto_install);
        assert!(handoff.to_json().is_err());
    }
    Ok(())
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
