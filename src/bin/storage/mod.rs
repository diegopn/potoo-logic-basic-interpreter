use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use potoo_logic_basic_interpreter::{Records, Snapshot};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 256 * 1024 * 1024;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    format: String,
    version: u32,
    data: T,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Database {
    pub fields: Vec<(String, usize)>,
    pub records: Records,
}

pub(super) trait Data: Serialize + DeserializeOwned {
    const FORMAT: &'static str;
    fn valid(&self) -> bool {
        true
    }
    fn can_replace(&self, _previous: &Self) -> bool {
        true
    }
}

impl Data for Snapshot {
    const FORMAT: &'static str = "potoo-logic-basic-memories";
}

impl Data for Database {
    const FORMAT: &'static str = "potoo-logic-basic-database";

    fn valid(&self) -> bool {
        self.fields
            .iter()
            .enumerate()
            .all(|(index, (name, width))| {
                !name.trim().is_empty()
                    && *width > 0
                    && !self.fields[..index]
                        .iter()
                        .any(|(field, _)| field.eq_ignore_ascii_case(name))
            })
            && self.records.iter().flatten().all(|record| {
                record.len() == self.fields.len()
                    && self
                        .fields
                        .iter()
                        .all(|(name, _)| record.contains_key(name))
            })
    }

    fn can_replace(&self, previous: &Self) -> bool {
        self.fields == previous.fields
    }
}

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn decode<T: Data>(bytes: &[u8]) -> io::Result<T> {
    let document: Document<T> = serde_json::from_slice(bytes).map_err(invalid)?;
    if document.format != T::FORMAT || document.version != VERSION || !document.data.valid() {
        return Err(invalid("unrecognized storage format, version or data"));
    }
    Ok(document.data)
}

pub(super) fn read<T: Data>(path: &Path) -> io::Result<Option<T>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() => {
            return Err(invalid("storage path is not a regular file"));
        }
        Ok(metadata) if metadata.len() > MAX_BYTES => {
            return Err(invalid("storage file exceeds size limit"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("storage file exceeds size limit"));
    }
    decode(&bytes).map(Some)
}

pub(super) fn write<T: Data>(path: &Path, data: &T) -> io::Result<()> {
    let check_existing = || -> io::Result<()> {
        if let Some(previous) = read::<T>(path)? {
            if !data.can_replace(&previous) {
                return Err(invalid("storage schema differs"));
            }
        }
        Ok(())
    };
    check_existing()?;
    let bytes = serde_json::to_vec(&Document {
        format: T::FORMAT.to_owned(),
        version: VERSION,
        data,
    })
    .map_err(invalid)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("storage file exceeds size limit"));
    }
    decode::<T>(&bytes)?;
    let temporary = temporary_path(path);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        check_existing()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(
        ".tmp-{}-{}",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use potoo_logic_basic_interpreter::{HostMemory, HostValue};

    #[test]
    fn memory_values_round_trip_without_losing_types() {
        let snapshot = Snapshot::from([(
            "VALUES".into(),
            HostMemory::Array(vec![
                None,
                Some(HostValue::Text("ação\n".into())),
                Some(HostValue::Number(-12.5)),
                Some(HostValue::Logic(true)),
                Some(HostValue::Color(1, 2, 255)),
                Some(HostValue::Object("object".into())),
                Some(HostValue::Sound("sound".into())),
                Some(HostValue::Array(vec![None])),
            ]),
        )]);
        let bytes = serde_json::to_vec(&Document {
            format: Snapshot::FORMAT.to_owned(),
            version: VERSION,
            data: &snapshot,
        })
        .unwrap();
        assert_eq!(decode::<Snapshot>(&bytes).unwrap(), snapshot);
    }

    #[test]
    fn numbers_keep_their_exact_bits() {
        let numbers = [0.8455124082255701, f64::MIN_POSITIVE, f64::MAX, -0.0];
        for number in numbers {
            let snapshot =
                Snapshot::from([("X".into(), HostMemory::Scalar(HostValue::Number(number)))]);
            let bytes = serde_json::to_vec(&Document {
                format: Snapshot::FORMAT.to_owned(),
                version: VERSION,
                data: &snapshot,
            })
            .unwrap();
            let decoded = decode::<Snapshot>(&bytes).unwrap();
            let HostMemory::Scalar(HostValue::Number(actual)) = decoded["X"] else {
                panic!("expected a number");
            };
            assert_eq!(actual.to_bits(), number.to_bits());
        }
    }

    #[test]
    fn invalid_values_and_versions_are_rejected() {
        let snapshot =
            Snapshot::from([("X".into(), HostMemory::Scalar(HostValue::Number(f64::NAN)))]);
        let mut document = Document {
            format: Snapshot::FORMAT.to_owned(),
            version: VERSION,
            data: snapshot,
        };
        assert!(decode::<Snapshot>(&serde_json::to_vec(&document).unwrap()).is_err());
        document.data.clear();
        document.version += 1;
        assert!(decode::<Snapshot>(&serde_json::to_vec(&document).unwrap()).is_err());
    }
}
