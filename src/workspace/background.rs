use std::{cell::RefCell, path::PathBuf, rc::Rc};

use gpui::{
    AnyElement, App, ImageSource, IntoElement, ObjectFit, ParentElement, Styled, StyledImage, div,
    img,
};

use crate::settings::Settings;

/// The terminal's background image: the path it shows, and the path whose pixels gpui could not read.
pub struct Wallpaper {
    shown: String,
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
            failed: Rc::new(RefCell::new(None)),
        }
    }

    /// Shows the image at `image`, and drops the one it showed from gpui's cache.
    pub fn follow(&mut self, cx: &mut App, image: &str) {
        if image == self.shown {
            return;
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
