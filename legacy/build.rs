//! Embeds `res/migration-assistant.rc`, and through it the elevation manifest, on Windows targets.
//!
//! The manifest is optional so a host without a resource compiler can still build;
//! elevation is enforced at runtime by `Platform::require_elevation` regardless.

use embed_resource::CompilationResult;

const RESOURCE_SCRIPT: &str = "res/migration-assistant.rc";
const MANIFEST: &str = "res/migration-assistant.manifest";

fn main() -> Result<(), CompilationResult> {
    println!("cargo:rerun-if-changed={RESOURCE_SCRIPT}");
    println!("cargo:rerun-if-changed={MANIFEST}");

    let result = embed_resource::compile(RESOURCE_SCRIPT, embed_resource::NONE);
    if matches!(result, CompilationResult::NotAttempted(_)) {
        println!(
            "cargo:warning={result}; building without the elevation manifest. Start the binary \
             from an administrator console."
        );
    }
    result.manifest_optional()
}
