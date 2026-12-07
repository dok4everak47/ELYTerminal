//! The files a setting may name: the background image and the programs.

use std::{env, ffi::OsStr, path::Path};

use anyhow::Context as _;

/// The image at `image`: a file at a full path this user may read.
pub(super) fn image_path(image: &str) -> anyhow::Result<()> {
    let path = Path::new(image);
    anyhow::ensure!(
        path.is_absolute(),
        "background_image is {image:?}, which is not a full path"
    );
    anyhow::ensure!(
        path.is_file(),
        "background_image is {image:?}, which names no file"
    );
    std::fs::File::open(path)
        .with_context(|| format!("background_image is {image:?}, which cannot be read"))?;
    Ok(())
}

/// The program `field` names, as a session starts it or a row opens it: a file at a full path, or the first in `PATH`'s full folders.
pub fn program_path(field: &str, program: &str) -> anyhow::Result<String> {
    let folders = env::var_os("PATH").unwrap_or_default();
    find(field, program, &folders)
}

/// Whether `program` names a program the user's `PATH` holds, for a menu that offers it.
pub fn installed(program: &str) -> bool {
    find("agent", program, &env::var_os("PATH").unwrap_or_default()).is_ok()
}

/// `program`'s file, or the first one named so in `folders`, listed as `PATH` lists them.
pub(super) fn find(field: &str, program: &str, folders: &OsStr) -> anyhow::Result<String> {
    let path = Path::new(program);
    // A relative path, or a relative folder, would hang on each session's own folder.
    let found = if path.is_absolute() {
        runnable(path).then(|| path.to_path_buf())
    } else if path.components().count() == 1 {
        env::split_paths(folders)
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(program))
            .find(|file| runnable(file))
    } else {
        None
    };
    let found = found.with_context(|| format!("{field} is {program:?}, which names no program"))?;
    let text = found.to_str().with_context(|| {
        format!(
            "{field} is {program:?}, found at {}, which is not UTF-8",
            found.display()
        )
    })?;
    Ok(text.to_string())
}

/// Whether `path` is a file the running user may run, as the system answers, ACLs too.
pub(super) fn runnable(path: &Path) -> bool {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let Ok(name) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    path.is_file() && unsafe { libc::access(name.as_ptr(), libc::X_OK) } == 0
}
