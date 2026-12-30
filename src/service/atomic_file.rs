use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

const TEMP_FILE_SUFFIX: &str = ".tmp";

// Aynı dizindeki geçici dosyaya yazıp diske eşitler, sonra hedefin üzerine taşır; yarım dosya kalmaz
// Writes and syncs a temp file in the same directory, then renames it over the target; no half-written files
pub(super) fn write_atomic(path: &Path, payload: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(TEMP_FILE_SUFFIX);
    let result = write_synced(Path::new(&temp), payload).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn write_synced(path: &Path, payload: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(payload)?;
    file.sync_all()
}
