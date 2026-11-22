//! Pure PowerShell script handling: quoting, `-EncodedCommand` encoding, error trimming.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::utf16::encode_utf16le;

/// Prepended to every script. `Stop` is what makes a failed cmdlet abort the script instead
/// of letting the rest run and exit zero; the progress stream would corrupt captured JSON.
pub const PREAMBLE: &str = "\
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$OutputEncoding = [System.Text.Encoding]::UTF8
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
";

/// `ConvertTo-Json` silently flattens anything deeper than its default depth of 2.
pub const JSON_DEPTH: u32 = 6;

/// The `-EncodedCommand` argument for `script`: base64 of UTF-16LE, preamble included.
///
/// Neither `-Command` (re-parsed quoting) nor a temp `.ps1` (TOCTOU in an elevated process)
/// is safe here.
pub fn encode_script(script: &str) -> String {
    STANDARD.encode(encode_utf16le(&format!("{PREAMBLE}{script}")))
}

/// A single-quoted PowerShell literal, which interpolates nothing.
pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// The message line of a PowerShell error record, without the `At line:` / `+` noise.
pub fn first_useful_line(stderr: &str) -> Option<&str> {
    stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('+') && !line.starts_with("At line:"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::utf16::decode_utf16le;

    fn decode(encoded: &str) -> String {
        decode_utf16le(&STANDARD.decode(encoded).unwrap_or_default())
    }

    #[test]
    fn scripts_round_trip_through_the_encoding_with_the_preamble_first() {
        let script = "$p = Get-Partition -DriveLetter 'C'\nif ($p.Size -gt 0) { 'ok' }\n\u{1F600}";
        assert_eq!(
            decode(&encode_script(script)),
            format!("{PREAMBLE}{script}")
        );
    }

    #[test]
    fn the_preamble_stops_on_the_first_error() {
        assert!(PREAMBLE.starts_with("$ErrorActionPreference = 'Stop'"));
    }

    #[test]
    fn quoting_doubles_embedded_quotes_and_nothing_else() {
        assert_eq!(quote("C:\\Windows"), "'C:\\Windows'");
        assert_eq!(quote("$env:PATH"), "'$env:PATH'");
        assert_eq!(
            quote("'; Remove-Item C:\\ -Recurse; '"),
            "'''; Remove-Item C:\\ -Recurse; '''"
        );
    }

    #[test]
    fn the_first_useful_line_skips_powershell_noise() {
        let stderr = "\
Resize-Partition : The size of the extent is invalid.
At line:1 char:1
+ Resize-Partition -DriveLetter C -Size 123
    + CategoryInfo          : InvalidArgument";
        assert_eq!(
            first_useful_line(stderr),
            Some("Resize-Partition : The size of the extent is invalid.")
        );
    }
}
