//! Guards `src/lib.rs` against drifting from its mirror in `crownos-installer`.
//!
//! Only declarations and serde attributes are compared; prose legitimately differs. The test
//! skips when the sibling checkout is absent, since CI checks out one repository.

use std::path::{Path, PathBuf};

const OURS: &str = "src/lib.rs";
const MIRROR: &str = "../../../crownos-installer/src/oobe.rs";
const SCHEMA_VERSION_DECLARATION: &str = "pub const SCHEMA_VERSION";

fn sources() -> Option<(String, String)> {
    let mirror: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(MIRROR);
    if !mirror.is_file() {
        eprintln!("skipping: no mirror at {}", mirror.display());
        return None;
    }
    let ours = std::fs::read_to_string(OURS).expect("our oobe.rs is readable");
    let theirs = std::fs::read_to_string(&mirror).expect("the mirror is readable");
    Some((ours, theirs))
}

/// Every line that decides the JSON shape.
fn declarations(source: &str) -> Vec<&str> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| {
            [
                "pub struct ",
                "pub enum ",
                "pub const ",
                "#[serde(",
                "#[derive(",
            ]
            .iter()
            .any(|prefix| line.starts_with(prefix))
                || (line.starts_with("pub ") && line.contains(':'))
                || is_variant(line)
        })
        .map(|line| line.trim_end_matches(',').trim())
        .collect()
}

/// `File { size_bytes: u64 },` or `Ext4,`.
fn is_variant(line: &str) -> bool {
    line.starts_with(|first: char| first.is_ascii_uppercase())
        && !line.starts_with("Self")
        && (line.ends_with(',') || line.ends_with('}'))
}

fn missing_from(source: &[&str], other: &[&str]) -> String {
    let missing: Vec<_> = source
        .iter()
        .filter(|line| !other.contains(line))
        .map(|line| format!("  {line}"))
        .collect();
    if missing.is_empty() {
        "  (nothing)".to_owned()
    } else {
        missing.join("\n")
    }
}

#[test]
fn the_schema_mirror_has_not_drifted() {
    let Some((ours, theirs)) = sources() else {
        return;
    };
    let (ours, theirs) = (declarations(&ours), declarations(&theirs));
    assert!(
        ours.iter().all(|line| theirs.contains(line))
            && theirs.iter().all(|line| ours.contains(line)),
        "oobe.rs has drifted from {MIRROR}.\n\nOnly in migration-assistant:\n{}\n\nOnly in \
         crownos-installer:\n{}\n\nUpdate both, and bump SCHEMA_VERSION if the change is not \
         backward compatible.",
        missing_from(&ours, &theirs),
        missing_from(&theirs, &ours),
    );
}

#[test]
fn both_copies_declare_the_same_schema_version() {
    let Some((ours, theirs)) = sources() else {
        return;
    };
    let version = |source: &str| {
        source
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with(SCHEMA_VERSION_DECLARATION))
            .map(str::to_owned)
    };
    assert_eq!(version(&ours), version(&theirs));
    assert!(version(&ours).is_some(), "SCHEMA_VERSION must be declared");
}
