//! TermiNai's own terminfo entry, written where a session's programs can find it.

use std::path::{Path, PathBuf};

/// The entry, compiled from `assets/terminfo/terminai.terminfo` with `tic -x`.
const ENTRY: &[u8] = include_bytes!("../../assets/terminfo/terminai");

/// Writes the entry beside `settings.json` and answers the folder `TERMINFO` names.
pub fn install(dir: &Path) -> std::io::Result<PathBuf> {
    let folder = dir.join("terminfo");
    let at = folder.join("74");
    std::fs::create_dir_all(&at)?;
    let file = at.join("terminai");
    if std::fs::read(&file).is_ok_and(|held| held == ENTRY) {
        return Ok(folder);
    }
    log::info!("terminfo: writing {}", file.display());
    std::fs::write(&file, ENTRY)?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_lands_where_terminfo_reads_it_and_stays_once_written() {
        let dir = std::env::temp_dir().join(format!("terminai-terminfo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = install(&dir).expect("the entry");
        assert_eq!(folder, dir.join("terminfo"));
        let at = folder.join("74").join("terminai");
        assert_eq!(std::fs::read(&at).expect("the entry"), ENTRY);
        // A second install finds it already there.
        install(&dir).expect("the entry again");
        std::fs::remove_dir_all(&dir).expect("the folder goes");
    }
}
