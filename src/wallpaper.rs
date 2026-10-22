use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, ImageSource, ImgResourceLoader, IntoElement, ObjectFit, ParentElement,
    RenderImage, Resource, Styled, StyledImage, Window, div, img,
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
        if let Some(loaded) = self.loaded.take()
            && let Err(error) = window.drop_image(loaded)
        {
            log::error!("app: the background image's tile stays: {error:#}");
        }
        if !self.shown.is_empty() {
            ImageSource::from(PathBuf::from(&self.shown)).remove_asset(cx);
        }
        self.shown = image.to_string();
        *self.failed.borrow_mut() = None;
        if image.is_empty() {
            log::info!("app: the terminal shows no background image");
        } else {
            log::info!("app: the terminal's background image is {image:?}");
        }
    }

    /// The image behind the terminal's text, at the settings' opacity; none while it would show nothing.
    pub fn element(&self, settings: &Settings) -> Option<AnyElement> {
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
                .into_any_element(),
        )
    }
}

/// The decoded image at `image`, from the cache the wallpaper paints: none until it lands, none if it cannot.
fn decoded(window: &mut Window, cx: &mut App, image: &str) -> Option<Arc<RenderImage>> {
    let resource = Resource::from(PathBuf::from(image));
    window.get_asset::<ImgResourceLoader>(&resource, cx)?.ok()
}

/// Whether the settings' image draws: a path, an opacity, and pixels the cache holds.
fn drawn(window: &mut Window, cx: &mut App, settings: &Settings) -> bool {
    !settings.background_image.is_empty()
        && settings.background_image_opacity > 0.0
        && decoded(window, cx, &settings.background_image).is_some()
}

/// The alpha a program's ground paints at: whole over a drawn image, else the window's.
pub fn ground_alpha(window: &mut Window, cx: &mut App, settings: &Settings) -> f32 {
    if drawn(window, cx, settings) {
        1.0
    } else {
        settings.background_opacity
    }
}
