use crate::billing::{persist_output, temporary_output};
use opsd::types::{ImportEmploymentRequest, ImportPayrollId};
use std::{fs, io, io::Write, path::Path};
use uuid::Uuid;

pub(super) fn read_request(
    path: &Path,
) -> Result<ImportEmploymentRequest, Box<dyn std::error::Error>> {
    let mut request: ImportEmploymentRequest = serde_json::from_reader(fs::File::open(path)?)?;
    let import = &mut request.payroll_import;
    if import.payroll_id == ImportPayrollId::Generate && import.idempotency_key.is_none() {
        let key_path = path.canonicalize()?.with_added_extension("opsctl-key");
        import.idempotency_key = Some(saved_key(&key_path).map_err(|err| {
            format!(
                "could not use import key file {}: {err}",
                key_path.display()
            )
        })?);
    }
    Ok(request)
}

fn saved_key(path: &Path) -> io::Result<Uuid> {
    fn read_key(path: &Path) -> io::Result<Uuid> {
        let contents = fs::read_to_string(path)?;
        Uuid::parse_str(contents.trim())
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
    }

    match read_key(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        result => return result,
    }
    let key = Uuid::new_v4();
    let mut file = temporary_output(path)?;
    writeln!(file, "{key}")?;
    // Publish the complete key before sending. Concurrent invocations use the winner's key.
    match persist_output(file, path) {
        Ok(()) => Ok(key),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => read_key(path),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_first_attempts_share_a_key_and_an_invalid_file_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("import.json.opsctl-key");
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let first = scope.spawn(|| {
                start.wait();
                saved_key(&path).unwrap()
            });
            start.wait();
            assert_eq!(saved_key(&path).unwrap(), first.join().unwrap());
        });
        fs::write(&path, "incomplete").unwrap();
        assert_eq!(
            saved_key(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "incomplete");
    }
}
