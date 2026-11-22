//! Byte counts: units, alignment and display.

pub const MIB: u64 = 1024 * 1024;
pub const GIB: u64 = 1024 * MIB;

/// Partition alignment used everywhere; matches what Windows and `sfdisk` default to.
pub const ALIGNMENT_BYTES: u64 = MIB;

const WHOLE_GIB_FROM: f64 = 100.0;

/// Binary units with decimal labels, the way Windows Explorer and GNOME Disks show sizes.
pub fn format_bytes(bytes: u64) -> String {
    let gib = bytes as f64 / GIB as f64;
    if gib >= WHOLE_GIB_FROM {
        format!("{gib:.0} GB")
    } else if gib >= 1.0 {
        format!("{} GB", gib_text(bytes))
    } else {
        format!("{:.0} MB", bytes as f64 / MIB as f64)
    }
}

pub const fn align_up(bytes: u64) -> u64 {
    bytes.saturating_add(ALIGNMENT_BYTES - 1) / ALIGNMENT_BYTES * ALIGNMENT_BYTES
}

pub const fn align_down(bytes: u64) -> u64 {
    bytes / ALIGNMENT_BYTES * ALIGNMENT_BYTES
}

/// Rounds to the nearest `step`, then clamps into `[min, max]`; `min` wins when the range is
/// empty, so this never panics.
pub fn snap(bytes: u64, step: u64, min: u64, max: u64) -> u64 {
    let step = step.max(1);
    (bytes.saturating_add(step / 2) / step * step)
        .min(max)
        .max(min)
}

/// Gigabytes for an editable field: `128`, or `25.4` when not a whole number.
pub fn gib_text(bytes: u64) -> String {
    let gib = bytes as f64 / GIB as f64;
    let mut text = format!("{gib:.1}");
    if text.ends_with(".0") {
        text.truncate(text.len() - 2);
    }
    text
}

/// Parses what a user types into a gigabyte field: `128`, `128.5`, `128,5`, `128 GB`.
pub fn parse_gib(text: &str) -> Option<u64> {
    let number = text
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_alphabetic() || c.is_whitespace())
        .replace(',', ".");
    let gib: f64 = number.parse().ok()?;
    (gib.is_finite() && gib >= 0.0).then(|| (gib * GIB as f64).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_render_with_precision_that_matches_their_magnitude() {
        assert_eq!(format_bytes(48 * GIB + GIB / 2), "48.5 GB");
        assert_eq!(format_bytes(99 * GIB), "99 GB");
        assert_eq!(format_bytes(20 * GIB), "20 GB");
        assert_eq!(format_bytes(25 * GIB + 310 * MIB), "25.3 GB");
        assert_eq!(format_bytes(100 * GIB), "100 GB");
        assert_eq!(format_bytes(512 * GIB), "512 GB");
        assert_eq!(format_bytes(256 * MIB), "256 MB");
    }

    #[test]
    fn alignment_rounds_in_the_requested_direction() {
        assert_eq!(align_up(0), 0);
        assert_eq!(align_up(1), MIB);
        assert_eq!(align_up(MIB), MIB);
        assert_eq!(align_up(MIB + 1), 2 * MIB);
        assert_eq!(align_down(0), 0);
        assert_eq!(align_down(MIB - 1), 0);
        assert_eq!(align_down(MIB + 1), MIB);
    }

    #[test]
    fn snapping_rounds_to_the_step_and_keeps_unaligned_ends_reachable() {
        assert_eq!(snap(10 * GIB + GIB / 3, GIB, 0, 100 * GIB), 10 * GIB);
        assert_eq!(snap(10 * GIB + 2 * GIB / 3, GIB, 0, 100 * GIB), 11 * GIB);
        let min = 25 * GIB + 400 * MIB;
        assert_eq!(snap(0, GIB, min, 100 * GIB), min);
        assert_eq!(snap(u64::MAX, GIB, min, 100 * GIB), 100 * GIB);
        assert_eq!(snap(50 * GIB, GIB, 60 * GIB, 40 * GIB), 60 * GIB);
    }

    #[test]
    fn gigabyte_text_round_trips() {
        assert_eq!(gib_text(128 * GIB), "128");
        assert_eq!(gib_text(25 * GIB + 410 * MIB), "25.4");
        assert_eq!(parse_gib("128"), Some(128 * GIB));
        assert_eq!(parse_gib(" 128 GB "), Some(128 * GIB));
        assert_eq!(parse_gib("12,5"), Some(12 * GIB + GIB / 2));
        assert_eq!(parse_gib(""), None);
        assert_eq!(parse_gib("-4"), None);
        assert_eq!(parse_gib("lots"), None);
    }

    #[test]
    fn aligning_up_never_overflows() {
        assert_eq!(align_up(u64::MAX) % ALIGNMENT_BYTES, 0);
    }
}
