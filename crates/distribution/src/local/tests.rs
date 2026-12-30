use super::*;
use install_platform::{Architecture, Host};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;
use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn release(source: &Path, sequence: u64) -> Result<String> {
    let key =
        Ed25519KeyPair::from_seed_unchecked(&[33; 32]).map_err(|_| anyhow::anyhow!("test key"))?;
    let digest = format!("{:x}", Sha256::digest(b"mock"));
    let artifact = json!({"url":"https://example.test/image","mirrors":[],"size":4,
        "sha256":digest,"signature":"https://example.test/image.sig"});
    let mut payload = Vec::new();
    for path in [
        "crownos/boot/aarch64/crownos.efi",
        "crownos/aarch64/airootfs.sfs",
    ] {
        fs::create_dir_all(
            source
                .join(path)
                .parent()
                .ok_or_else(|| anyhow::anyhow!("path"))?,
        )?;
        fs::write(source.join(path), b"mock")?;
        payload.push(json!({"path":path,"sha256":digest,"size":4}));
    }
    let data = serde_json::to_vec(&json!({"schema_version":1,"sequence":sequence,"entries":[{
        "models":["Board"],"platform":"arm64","host":"linux","architecture":"aarch64",
        "status":"stable","version":"1.0.0","minimum_assistant":VERSION,"handoff_version":2,
        "limitations":[],"guide":"https://example.test/install","assistant":artifact,
        "image":artifact,"payload":payload}]}))?;
    fs::write(source.join("catalog.sig"), hex(key.sign(&data).as_ref()))?;
    fs::write(source.join("catalog.json"), data)?;
    Ok(hex(key.public_key().as_ref()))
}

#[test]
fn rechecks_files_and_sequence_at_the_privilege_boundary() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("user");
    let state = temp.path().join("system");
    let machine = Machine {
        host: Host::Linux,
        architecture: Architecture::Aarch64,
        models: vec!["Board".into()],
    };
    let key = release(&source, 5)?;
    let run = || verify_to(&source, &state, &machine, false, &key);
    let verified = run()?;
    let path = "crownos/boot/aarch64/crownos.efi";
    fs::write(source.join(path), b"edit")?;
    assert_eq!(fs::read(verified.directory.path().join(path))?, b"mock");
    assert!(run().is_err());
    release(&source, 4)?;
    assert!(run().is_err());
    release(&source, 6)?;
    fs::write(source.join("catalog.sig"), "00".repeat(64))?;
    assert!(run().is_err());
    assert_eq!(cache::minimum_sequence(&state)?, 5);
    drop(verified);
    assert!(
        !fs::read_dir(state)?
            .flatten()
            .any(|item| item.path().is_dir())
    );
    Ok(())
}
