//! UTF-16LE, the string encoding of UEFI load options and PowerShell's `-EncodedCommand`.

pub fn encode_utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub fn encode_utf16le_nul(text: &str) -> Vec<u8> {
    let mut encoded = encode_utf16le(text);
    encoded.extend_from_slice(&[0, 0]);
    encoded
}

pub fn decode_utf16le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_is_little_endian() {
        assert_eq!(encode_utf16le("AB"), [0x41, 0x00, 0x42, 0x00]);
    }

    #[test]
    fn the_nul_terminated_form_ends_with_a_zero_unit() {
        assert_eq!(encode_utf16le_nul("A"), [0x41, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn astral_characters_take_a_surrogate_pair() {
        let encoded = encode_utf16le("\u{1F600}");
        assert_eq!(encoded.len(), 4);
        assert_eq!(decode_utf16le(&encoded), "\u{1F600}");
    }
}
