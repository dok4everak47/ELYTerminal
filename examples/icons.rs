//! Renders the macOS icon: `icons iconset SVG FOLDER`.

use std::path::Path;

use anyhow::{Context as _, bail};
use resvg::{tiny_skia, usvg};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let form = args.next().context("icons: name a form, iconset")?;
    let svg = args.next().context("icons: name an SVG to render")?;
    let out = args.next().context("icons: name where to write")?;
    let data = std::fs::read(&svg).with_context(|| format!("icons: cannot read {svg}"))?;
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default())
        .with_context(|| format!("icons: {svg} is not an SVG"))?;
    match form.as_str() {
        "iconset" => iconset(&tree, &out)?,
        other => bail!("icons: no form {other}; iconset"),
    }
    println!("icons: {svg} drawn into {out}");
    Ok(())
}

/// A macOS iconset: each size at 1x and 2x.
fn iconset(tree: &usvg::Tree, out: &str) -> anyhow::Result<()> {
    std::fs::create_dir_all(out).with_context(|| format!("icons: cannot make {out}"))?;
    for points in [16, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let png = Path::new(out).join(format!("icon_{points}x{points}{suffix}.png"));
            std::fs::write(&png, draw(tree, points * scale)?)
                .with_context(|| format!("icons: cannot write {}", png.display()))?;
        }
    }
    Ok(())
}

/// The SVG drawn into a square PNG `side` pixels wide.
fn draw(tree: &usvg::Tree, side: u32) -> anyhow::Result<Vec<u8>> {
    let mut pixmap = tiny_skia::Pixmap::new(side, side).context("icons: no pixmap")?;
    let fit = side as f32 / tree.size().width();
    let transform = tiny_skia::Transform::from_scale(fit, fit);
    resvg::render(tree, transform, &mut pixmap.as_mut());
    pixmap.encode_png().context("icons: cannot encode a PNG")
}
