//! A picture on the clipboard, written to a file the session's shell reads.

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use anyhow::Context as _;
use gpui::{ClipboardEntry, ClipboardItem, ImageFormat};

/// How many pictures this run has written: a name no earlier paste takes.
static PASTES: AtomicU32 = AtomicU32::new(0);

/// The first picture on `item`, written under the system's temp folder; none when it holds no picture.
pub fn image(item: &ClipboardItem) -> anyhow::Result<Option<PathBuf>> {
    let Some(picture) = item.entries.iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    }) else {
        return Ok(None);
    };
    let format = extension(picture.format);
    let count = PASTES.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "terminai-paste-{}-{count}.{format}",
        std::process::id()
    ));
    fs::write(&path, &picture.bytes)
        .with_context(|| format!("cannot write the pasted image to {}", path.display()))?;
    log::info!(
        "paste: a {format} image of {} bytes at {}",
        picture.bytes.len(),
        path.display()
    );
    Ok(Some(path))
}

/// The text `item` pastes: its text, else the path of its picture, quoted for `quote`; none when it holds neither.
pub fn pasted(item: &ClipboardItem, quote: super::drop::Quote) -> anyhow::Result<Option<String>> {
    if let Some(text) = item.text() {
        return Ok(Some(text));
    }
    let Some(path) = image(item)? else {
        return Ok(None);
    };
    super::drop::typed(std::slice::from_ref(&path), quote).map(Some)
}

/// The extension a picture of `format` is written with.
pub fn extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Svg => "svg",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tiff",
        ImageFormat::Ico => "ico",
        ImageFormat::Pnm => "pnm",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ClipboardString, Image};

    fn item(entries: Vec<ClipboardEntry>) -> ClipboardItem {
        ClipboardItem { entries }
    }

    #[test]
    fn a_picture_is_written_where_the_path_names_it() {
        let bytes = vec![0x89, b'P', b'N', b'G'];
        let pasted = item(vec![ClipboardEntry::Image(Image {
            format: ImageFormat::Png,
            bytes: bytes.clone(),
            id: 7,
        })]);
        let path = image(&pasted).expect("a picture writes").expect("one");
        assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("png"));
        assert_eq!(fs::read(&path).expect("it reads back"), bytes);
        std::fs::remove_file(&path).expect("it goes again");
    }

    #[test]
    fn text_alone_writes_no_file() {
        let text = item(vec![ClipboardEntry::String(ClipboardString::new(
            "hello".into(),
        ))]);
        assert_eq!(image(&text).expect("no picture"), None);
    }

    #[test]
    fn each_format_keeps_its_own_extension() {
        for (format, name) in [
            (ImageFormat::Png, "png"),
            (ImageFormat::Jpeg, "jpg"),
            (ImageFormat::Webp, "webp"),
            (ImageFormat::Gif, "gif"),
            (ImageFormat::Svg, "svg"),
            (ImageFormat::Bmp, "bmp"),
            (ImageFormat::Tiff, "tiff"),
            (ImageFormat::Ico, "ico"),
            (ImageFormat::Pnm, "pnm"),
        ] {
            assert_eq!(extension(format), name);
        }
    }
}
