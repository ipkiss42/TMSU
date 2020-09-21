//! This module contains various utility functions and macros,
//! intended to be used in unit tests only.

use std::env;
use std::fs;
use std::path::Path;

use crate::errors::*;

/// Join several parts of a path into a single PathBuf
/// Copied from https://stackoverflow.com/a/40567215/2292504
macro_rules! join {
    ($base:expr, $($segment:expr),+) => {{
        let mut base: ::std::path::PathBuf = $base.into();
        $(
            base.push($segment);
        )*
        base
    }}
}

// TODO: support Windows?
/// Create (or re-create) a `dst` symlink pointing to `src`
pub fn create_symlink<P1, P2>(src: P1, dst: P2)
where
    P1: AsRef<Path>,
    P2: AsRef<Path>,
{
    let (src, dst) = (src.as_ref(), dst.as_ref());

    // Remove the target if it exists
    let attr = fs::symlink_metadata(dst);
    if let Ok(metadata) = attr {
        if metadata.file_type().is_dir() {
            fs::remove_dir(dst).unwrap();
        } else {
            fs::remove_file(dst).unwrap();
        }
    }

    std::os::unix::fs::symlink(src, dst).unwrap();
}

// Create a temporary directory and call the callback, making sure to
// delete the directory if there was no failure
pub fn within_temp_directory<P, F>(dir_name: P, callback: F) -> Result<()>
where
    P: AsRef<Path>,
    F: FnOnce(&Path) -> Result<()>,
{
    let directory = env::temp_dir().join(dir_name);

    // (Re-)create the directory structure
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir_all(&directory)?;

    callback(&directory)?;

    // Clean up on success
    fs::remove_dir_all(&directory)?;
    Ok(())
}
