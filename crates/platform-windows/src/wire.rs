//! The PowerShell scripts this backend runs and the JSON shapes they emit.

use serde::{Deserialize, Deserializer};
use uuid::Uuid;

use migration_disk::{Partition, PartitionTable, SupportedSize};
use migration_preflight::{Encryption, SecureBoot};
use migration_util::powershell::{JSON_DEPTH, quote};
use migration_util::serde_uuid;

const PARTITION_FIELDS: &str = "PartitionNumber,Offset,Size,Guid,GptType";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawDisk {
    pub number: u32,
    pub partition_style: String,
    #[serde(default, deserialize_with = "serde_uuid::lenient")]
    pub guid: Option<Uuid>,
    pub size: u64,
    pub logical_sector_size: u32,
}

impl RawDisk {
    pub fn partition_table(&self) -> PartitionTable {
        PartitionTable::from_label(&self.partition_style)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawPartition {
    pub partition_number: u32,
    pub offset: u64,
    pub size: u64,
    #[serde(default, deserialize_with = "serde_uuid::lenient")]
    pub guid: Option<Uuid>,
    #[serde(default, deserialize_with = "serde_uuid::lenient")]
    pub gpt_type: Option<Uuid>,
}

impl From<RawPartition> for Partition {
    fn from(raw: RawPartition) -> Self {
        Self {
            number: raw.partition_number,
            offset: raw.offset,
            size: raw.size,
            partuuid: raw.guid,
            type_guid: raw.gpt_type,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct HostLayout {
    pub disk: RawDisk,
    pub host_partition_number: u32,
    #[serde(deserialize_with = "one_or_many")]
    pub partitions: Vec<RawPartition>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PartitionList {
    #[serde(deserialize_with = "one_or_many")]
    pub partitions: Vec<RawPartition>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawSupportedSize {
    pub size_min: u64,
    pub size_max: u64,
}

impl From<RawSupportedSize> for SupportedSize {
    fn from(raw: RawSupportedSize) -> Self {
        Self {
            min: raw.size_min,
            max: raw.size_max,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RawFacts {
    pub secure_boot: String,
    pub encryption: String,
    pub total_physical_memory: Option<u64>,
}

impl RawFacts {
    pub fn secure_boot(&self) -> SecureBoot {
        match self.secure_boot.as_str() {
            "enabled" => SecureBoot::Enabled,
            "disabled" => SecureBoot::Disabled,
            _ => SecureBoot::Unsupported,
        }
    }

    pub fn encryption(&self) -> Encryption {
        match self.encryption.as_str() {
            "active" => Encryption::Active,
            "available" => Encryption::Available,
            _ => Encryption::None,
        }
    }
}

/// `ConvertTo-Json` emits a lone object, not a one-element array, for a single result.
fn one_or_many<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany<T> {
        Many(Vec<T>),
        One(T),
        None,
    }
    Ok(match Option::<OneOrMany<T>>::deserialize(deserializer)? {
        Some(OneOrMany::Many(items)) => items,
        Some(OneOrMany::One(item)) => vec![item],
        Some(OneOrMany::None) | None => Vec::new(),
    })
}

pub fn locate_script(drive_letter: char) -> String {
    format!(
        "$system = Get-Partition -DriveLetter {letter}
$disk = Get-Disk -Number $system.DiskNumber
[pscustomobject]@{{
  Disk = $disk | Select-Object Number,PartitionStyle,Guid,Size,LogicalSectorSize
  HostPartitionNumber = $system.PartitionNumber
  Partitions = @(Get-Partition -DiskNumber $system.DiskNumber | Select-Object {PARTITION_FIELDS})
}} | ConvertTo-Json -Depth {JSON_DEPTH} -Compress",
        letter = quote(&drive_letter.to_string()),
    )
}

pub fn partitions_script(disk: u32) -> String {
    format!(
        "[pscustomobject]@{{ Partitions = @(Get-Partition -DiskNumber {disk} | Select-Object \
         {PARTITION_FIELDS}) }} | ConvertTo-Json -Depth {JSON_DEPTH} -Compress"
    )
}

pub fn supported_size_script(disk: u32, partition: u32) -> String {
    format!(
        "Get-PartitionSupportedSize -DiskNumber {disk} -PartitionNumber {partition} | \
         Select-Object SizeMin,SizeMax | ConvertTo-Json -Depth {JSON_DEPTH} -Compress"
    )
}

/// `Confirm-SecureBootUEFI` throws on platforms without Secure Boot, and the encryption WMI
/// provider is absent on editions without BitLocker; both are caught as "unsupported".
pub fn facts_script(drive_letter: char) -> String {
    format!(
        "$secure = 'unsupported'
try {{ if (Confirm-SecureBootUEFI) {{ $secure = 'enabled' }} else {{ $secure = 'disabled' }} }} catch {{ }}
$encryption = 'none'
try {{
  $volumes = Get-CimInstance -Namespace 'root/cimv2/security/microsoftvolumeencryption' -ClassName 'Win32_EncryptableVolume' -ErrorAction Stop
  $encryption = 'available'
  $volume = $volumes | Where-Object {{ $_.DriveLetter -eq {letter} }} | Select-Object -First 1
  if ($volume -and $volume.ProtectionStatus -ne 0) {{ $encryption = 'active' }}
}} catch {{ }}
[pscustomobject]@{{
  SecureBoot = $secure
  Encryption = $encryption
  TotalPhysicalMemory = (Get-CimInstance -ClassName Win32_ComputerSystem).TotalPhysicalMemory
}} | ConvertTo-Json -Depth {JSON_DEPTH} -Compress",
        letter = quote(&format!("{drive_letter}:")),
    )
}

pub fn resize_script(disk: u32, partition: u32, new_size: u64) -> String {
    format!("Resize-Partition -DiskNumber {disk} -PartitionNumber {partition} -Size {new_size}")
}

pub fn create_partition_script(
    disk: u32,
    offset: u64,
    size: u64,
    letter: char,
    label: &str,
) -> String {
    format!(
        "$created = New-Partition -DiskNumber {disk} -Offset {offset} -Size {size} -DriveLetter {letter}
Format-Volume -DriveLetter {letter} -FileSystem FAT32 -NewFileSystemLabel {label} -Force -Confirm:$false | Out-Null
Get-Partition -DiskNumber {disk} -PartitionNumber $created.PartitionNumber | Select-Object {PARTITION_FIELDS} | ConvertTo-Json -Depth {JSON_DEPTH} -Compress",
        label = quote(label),
    )
}

pub fn remove_access_path_script(disk: u32, partition: u32, letter: char) -> String {
    format!(
        "Remove-PartitionAccessPath -DiskNumber {disk} -PartitionNumber {partition} -AccessPath {}",
        quote(&format!("{letter}:\\"))
    )
}

pub fn delete_partition_script(disk: u32, partition: u32) -> String {
    format!("Remove-Partition -DiskNumber {disk} -PartitionNumber {partition} -Confirm:$false")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESP_JSON: &str = r#"{"PartitionNumber":1,"Offset":1048576,"Size":272629760,
        "Guid":"{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}","GptType":"{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}"}"#;

    #[test]
    fn partitions_deserialize_from_powershell_json() {
        let partition: Partition = serde_json::from_str::<RawPartition>(ESP_JSON)
            .expect("deserializes")
            .into();
        assert!(partition.is_esp());
        assert_eq!(
            partition.partuuid.map(|guid| guid.to_string()).as_deref(),
            Some("a1b2c3d4-e5f6-7890-abcd-ef1234567890")
        );
        assert_eq!(partition.end(), 1_048_576 + 272_629_760);
    }

    #[test]
    fn a_single_partition_disk_still_yields_a_list() {
        let single: PartitionList =
            serde_json::from_str(&format!(r#"{{"Partitions":{ESP_JSON}}}"#)).expect("one object");
        assert_eq!(single.partitions.len(), 1);
        let many: PartitionList =
            serde_json::from_str(&format!(r#"{{"Partitions":[{ESP_JSON},{ESP_JSON}]}}"#))
                .expect("array");
        assert_eq!(many.partitions.len(), 2);
        let none: PartitionList = serde_json::from_str(r#"{"Partitions":null}"#).expect("null");
        assert!(none.partitions.is_empty());
    }

    #[test]
    fn the_host_layout_deserializes() {
        let json = format!(
            r#"{{"Disk":{{"Number":0,"PartitionStyle":"GPT","Guid":"{{01234567-89AB-CDEF-0123-456789ABCDEF}}",
            "Size":512110190592,"LogicalSectorSize":512}},"HostPartitionNumber":3,"Partitions":[{ESP_JSON}]}}"#
        );
        let layout: HostLayout = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(layout.disk.partition_table(), PartitionTable::Gpt);
        assert!(layout.disk.guid.is_some());
        assert_eq!(layout.host_partition_number, 3);
    }

    #[test]
    fn an_mbr_disk_has_no_guid() {
        let disk: RawDisk = serde_json::from_str(
            r#"{"Number":1,"PartitionStyle":"MBR","Guid":null,"Size":1000,"LogicalSectorSize":512}"#,
        )
        .expect("deserializes");
        assert_eq!(disk.partition_table(), PartitionTable::Mbr);
        assert_eq!(disk.guid, None);
    }

    #[test]
    fn supported_sizes_and_facts_deserialize() {
        let size: SupportedSize = serde_json::from_str::<RawSupportedSize>(
            r#"{"SizeMin":214748364800,"SizeMax":512110190592}"#,
        )
        .expect("deserializes")
        .into();
        assert_eq!(
            size,
            SupportedSize {
                min: 214_748_364_800,
                max: 512_110_190_592
            }
        );

        let facts: RawFacts = serde_json::from_str(
            r#"{"SecureBoot":"enabled","Encryption":"available","TotalPhysicalMemory":17179869184}"#,
        )
        .expect("deserializes");
        assert_eq!(facts.secure_boot(), SecureBoot::Enabled);
        assert_eq!(facts.encryption(), Encryption::Available);
    }

    #[test]
    fn scripts_quote_their_drive_letters() {
        assert!(locate_script('C').contains("-DriveLetter 'C'"));
        assert!(facts_script('D').contains("-eq 'D:'"));
        assert!(remove_access_path_script(0, 5, 'Y').ends_with("-AccessPath 'Y:\\'"));
    }
}
