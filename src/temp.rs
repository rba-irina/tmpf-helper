use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct TempFile {
    path: PathBuf,
    lock_path: PathBuf,
    keep: bool,
}

impl TempFile {
    pub fn create(dir: Option<&Path>, prefix: &str) -> io::Result<Self> {
        let base = match dir {
            Some(path) => path.to_path_buf(),
            None => std::env::temp_dir(),
        };
        fs::create_dir_all(&base)?;
        for _ in 0..64 {
            let candidate = base.join(unique_name(prefix));
            let lock_path = lock_path_for(&candidate);
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(_) => match OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .open(&candidate)
                {
                    Ok(_) => {
                        return Ok(Self {
                            path: candidate,
                            lock_path,
                            keep: false,
                        })
                    }
                    Err(err) => {
                        let _ = fs::remove_file(&lock_path);
                        if err.kind() != io::ErrorKind::AlreadyExists {
                            return Err(err);
                        }
                    }
                },
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not reserve a unique temp path",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn keep(&mut self) {
        self.keep = true;
    }

    pub fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&self.path)?;
        file.write_all(bytes)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
        let _ = fs::remove_file(&self.lock_path);
    }
}

fn unique_name(prefix: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{}-{}-{}-{}.tmp",
        sanitize(prefix),
        std::process::id(),
        now.as_nanos(),
        count
    )
}

fn sanitize(prefix: &str) -> String {
    let cleaned: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "tmpf".to_string()
    } else {
        cleaned
    }
}

fn lock_path_for(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".lock");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tmpf-test-{}-{}",
            std::process::id(),
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writes_and_removes_on_drop() {
        let root = temp_root("drop");
        let path;
        {
            let file = TempFile::create(Some(&root), "audit").unwrap();
            path = file.path().to_path_buf();
            file.write_all(b"hello").unwrap();
            assert!(path.exists());
        }
        assert!(!path.exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn keep_retains_payload_but_releases_lock() {
        let root = temp_root("keep");
        let path;
        let lock;
        {
            let mut file = TempFile::create(Some(&root), "audit").unwrap();
            path = file.path().to_path_buf();
            lock = lock_path_for(&path);
            file.write_all(b"kept").unwrap();
            file.keep();
        }
        assert!(path.exists());
        assert!(!lock.exists());
        assert_eq!(fs::read(&path).unwrap(), b"kept");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_distinct_paths() {
        let root = temp_root("distinct");
        let first = TempFile::create(Some(&root), "same").unwrap();
        let second = TempFile::create(Some(&root), "same").unwrap();
        assert_ne!(first.path(), second.path());
        let _ = fs::remove_dir_all(&root);
    }
}
