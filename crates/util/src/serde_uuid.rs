//! Deserializing GUIDs reported by PowerShell (`{A1B2…}`) and `lsblk` (`a1b2…`).

use serde::{Deserialize, Deserializer};
use uuid::Uuid;

/// `null`, an empty string or anything unparsable becomes `None` rather than failing the
/// whole record, so one odd partition cannot hide the rest of the disk.
pub fn lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Uuid>, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.and_then(|text| Uuid::parse_str(&text).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Holder {
        #[serde(default, deserialize_with = "lenient")]
        guid: Option<Uuid>,
    }

    fn parse(json: &str) -> Option<Uuid> {
        serde_json::from_str::<Holder>(json)
            .ok()
            .and_then(|holder| holder.guid)
    }

    #[test]
    fn braced_uppercase_and_plain_forms_are_the_same_guid() {
        let plain = parse(r#"{"guid":"a1b2c3d4-e5f6-7890-abcd-ef1234567890"}"#);
        assert!(plain.is_some());
        assert_eq!(
            parse(r#"{"guid":"{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}"}"#),
            plain
        );
    }

    #[test]
    fn missing_or_malformed_guids_become_none() {
        assert_eq!(parse(r#"{"guid":null}"#), None);
        assert_eq!(parse(r#"{"guid":""}"#), None);
        assert_eq!(parse(r#"{"guid":"{not-a-guid}"}"#), None);
        assert_eq!(parse("{}"), None);
    }
}
