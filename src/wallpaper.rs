use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Global, ImageSource, ImgResourceLoader, IntoElement, ObjectFit, ParentElement,
    RenderImage, Resource, Styled, StyledImage, Window, black, div, img, prelude::FluentBuilder,
    white,
};

use crate::settings::{Settings, SettingsStore};

/// The terminal's background image: the path it shows, the pixels the window holds, and the path it could not read.
pub struct Wallpaper {
    shown: String,
    /// The decoded image whose tile the window holds, for dropping when the path changes.
    loaded: Option<Arc<RenderImage>>,
    failed: Rc<RefCell<Option<String>>>,
}

impl Wallpaper {
    /// The image these settings name, logged once.
    pub fn new(settings: &Settings) -> Self {
        let shown = settings.background_image.clone();
        if !shown.is_empty() {
            log::info!("app: the terminal's background image is {shown:?}");
        }
        Self {
            shown,
            loaded: None,
            failed: Rc::new(RefCell::new(None)),
        }
    }

    /// Keeps the decoded image the window paints, so a path change can drop its tile.
    pub fn settle(&mut self, window: &mut Window, cx: &mut App) {
        let opacity = SettingsStore::get(cx).background_image_opacity;
        if self.shown.is_empty() || opacity <= 0.0 {
            // An image nothing draws still holds its pixels and the window's tile; let both go.
            if self.loaded.is_some() {
                self.drop_loaded(window, cx, "the background image no longer draws");
            }
            return;
        }
        if let Some(image) = decoded(window, cx, &self.shown) {
            self.loaded = Some(image);
        }
    }

    /// Shows the image at `image`, dropping the tile and the cache entry of the one it showed.
    pub fn follow(&mut self, window: &mut Window, cx: &mut App, image: &str) {
        if image == self.shown {
            return;
        }
        self.drop_loaded(window, cx, "the background image changed");
        self.shown = image.to_string();
        *self.failed.borrow_mut() = None;
        if image.is_empty() {
            log::info!("app: the terminal shows no background image");
        } else {
            log::info!("app: the terminal's background image is {image:?}");
        }
    }

    /// Drops the decoded image and the cache entry of the path it came from.
    fn drop_loaded(&mut self, window: &mut Window, cx: &mut App, why: &str) {
        if let Some(loaded) = self.loaded.take()
            && let Err(error) = window.drop_image(loaded)
        {
            log::error!("app: the background image's tile stays: {error:#}");
        }
        if !self.shown.is_empty() {
            ImageSource::from(PathBuf::from(&self.shown)).remove_asset(cx);
            log::info!("app: {why}, its pixels dropped");
        }
    }

    /// The image behind the terminal's text, at the settings' opacity; none while it would show nothing.
    pub fn element(&self, settings: &Settings, dark: bool) -> Option<AnyElement> {
        if self.shown.is_empty() || settings.background_image_opacity <= 0.0 {
            return None;
        }
        let failed = self.failed.clone();
        let named = self.shown.clone();
        let fallback = move || {
            let mut note = failed.borrow_mut();
            if note.as_deref() != Some(named.as_str()) {
                log::error!("app: the background image {named:?} failed to load");
                *note = Some(named.clone());
            }
            div().size_full().into_any_element()
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(settings.background_image_opacity)
                .child(
                    img(PathBuf::from(&self.shown))
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .with_fallback(fallback),
                )
                // A veil of the theme's own color, so text stays legible over any image.
                .child(veil(settings, dark))
                .into_any_element(),
        )
    }
}

/// The veil over the image, in `dark` for a dark theme, so the columns' text reads on any image.
fn veil(settings: &Settings, dark: bool) -> impl IntoElement {
    let color = if dark { black() } else { white() };
    div()
        .absolute()
        .inset_0()
        .when(settings.background_image_veil > 0.0, |veil| {
            veil.bg(color.alpha(settings.background_image_veil))
        })
}

/// The decoded image at `image`, from the cache the wallpaper paints: none until it lands, none if it cannot.
fn decoded(window: &mut Window, cx: &mut App, image: &str) -> Option<Arc<RenderImage>> {
    let resource = Resource::from(PathBuf::from(image));
    window.get_asset::<ImgResourceLoader>(&resource, cx)?.ok()
}

/// A window's wallpaper showing through the columns, which a drawn image clears the glass for.
#[derive(Default)]
struct Through(bool);

impl Global for Through {}

/// Whether the columns show no glass, so the image behind them shows through.
pub fn clear(cx: &App) -> bool {
    cx.try_global::<Through>().is_some_and(|through| through.0)
}

/// Notes whether the image these settings name draws, and dresses the app again when that changes.
pub fn through(window: &mut Window, cx: &mut App) {
    let image = SettingsStore::get(cx).background_image.clone();
    let opacity = SettingsStore::get(cx).background_image_opacity;
    let drawn = drawn(window, cx, &image, opacity);
    if cx.default_global::<Through>().0 == drawn {
        return;
    }
    cx.default_global::<Through>().0 = drawn;
    log::info!(
        "app: the image {} through the columns",
        if drawn { "shows" } else { "stops showing" }
    );
    super::themes::apply(cx);
}

/// Whether the image draws: a path, an opacity, and pixels the cache holds.
fn drawn(window: &mut Window, cx: &mut App, image: &str, opacity: f32) -> bool {
    !image.is_empty() && opacity > 0.0 && decoded(window, cx, image).is_some()
}

/// The alpha a program's ground paints at: whole over a drawn image, else the window's.
pub fn ground_alpha(
    window: &mut Window,
    cx: &mut App,
    image: &str,
    image_opacity: f32,
    background_opacity: f32,
) -> f32 {
    if drawn(window, cx, image, image_opacity) {
        1.0
    } else {
        background_opacity
    }
}
