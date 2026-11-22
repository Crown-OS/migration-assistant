//! Picking a free Windows drive letter from a `GetLogicalDrives` bitmask.

const LOWEST_CANDIDATE: char = 'D';
const HIGHEST_CANDIDATE: char = 'Z';

/// The highest unused letter from `Z:` down to `D:`; low letters collide with real hardware
/// and `A:`–`C:` are never handed out.
pub fn free_drive_letter(used_mask: u32) -> Option<char> {
    (LOWEST_CANDIDATE..=HIGHEST_CANDIDATE)
        .rev()
        .find(|letter| used_mask & letter_bit(*letter) == 0)
}

const fn letter_bit(letter: char) -> u32 {
    1 << (letter as u32 - 'A' as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_free_letter_is_preferred() {
        assert_eq!(free_drive_letter(0), Some('Z'));
        assert_eq!(free_drive_letter(letter_bit('Z')), Some('Y'));
    }

    #[test]
    fn bit_zero_is_drive_a() {
        assert_eq!(letter_bit('A'), 1);
        assert_eq!(letter_bit('Z'), 1 << 25);
    }

    #[test]
    fn a_b_and_c_are_never_offered() {
        let all_but_abc = (u32::MAX >> 6) << 3;
        assert_eq!(free_drive_letter(all_but_abc), None);
        assert_eq!(free_drive_letter(u32::MAX), None);
    }
}
