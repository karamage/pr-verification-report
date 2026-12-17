//! Reading input files under the limits in docs/contract.md, "読み込みの規則".

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

/// Policy and context: 1 MiB each.
pub const CONFIG_LIMIT: u64 = 1024 * 1024;
/// Each result file: 10 MiB.
pub const RESULT_LIMIT: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    Missing,
    Symlink,
    NotRegular,
    TooLarge,
    Unreadable,
}

impl ReadError {
    pub fn describe(self) -> &'static str {
        match self {
            ReadError::Missing => "ファイルがありません",
            ReadError::Symlink => "シンボリックリンクは読みません",
            ReadError::NotRegular => "通常のファイルではありません",
            ReadError::TooLarge => "サイズの上限を超えています",
            ReadError::Unreadable => "読み込めません",
        }
    }
}

fn classify(e: &io::Error) -> ReadError {
    if e.kind() == io::ErrorKind::NotFound {
        ReadError::Missing
    } else {
        ReadError::Unreadable
    }
}

/// Read a regular file of at most `limit` bytes.
///
/// With `follow_links == false` a symbolic link is refused, and the opened file
/// must be the very file that was inspected (same device and inode), so a link
/// swapped in between cannot redirect the read.
pub fn read_file(path: &Path, limit: u64, follow_links: bool) -> Result<Vec<u8>, ReadError> {
    let meta = if follow_links { fs::metadata(path) } else { fs::symlink_metadata(path) }.map_err(|e| classify(&e))?;
    if meta.file_type().is_symlink() {
        return Err(ReadError::Symlink);
    }
    if !meta.is_file() {
        return Err(ReadError::NotRegular);
    }
    if meta.len() > limit {
        return Err(ReadError::TooLarge);
    }
    let file = File::open(path).map_err(|e| classify(&e))?;
    let opened = file.metadata().map_err(|_| ReadError::Unreadable)?;
    if !opened.is_file() || !same_file(&meta, &opened) {
        return Err(ReadError::NotRegular);
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| ReadError::Unreadable)?;
    if bytes.len() as u64 > limit {
        return Err(ReadError::TooLarge);
    }
    Ok(bytes)
}

#[cfg(unix)]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

#[cfg(not(unix))]
fn same_file(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pvr-input-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_within_limit_and_refuses_beyond() {
        let dir = scratch("limit");
        let p = dir.join("a.json");
        fs::write(&p, b"12345").unwrap();
        assert_eq!(read_file(&p, 5, false).unwrap(), b"12345");
        assert_eq!(read_file(&p, 4, false).unwrap_err(), ReadError::TooLarge);
        assert_eq!(read_file(&dir.join("none"), 5, false).unwrap_err(), ReadError::Missing);
        assert_eq!(read_file(&dir, 5, false).unwrap_err(), ReadError::NotRegular);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_links_unless_asked_to_follow() {
        let dir = scratch("link");
        let target = dir.join("t.json");
        fs::write(&target, b"{}").unwrap();
        let link = dir.join("l.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert_eq!(read_file(&link, 10, false).unwrap_err(), ReadError::Symlink);
        assert_eq!(read_file(&link, 10, true).unwrap(), b"{}");
    }
}
