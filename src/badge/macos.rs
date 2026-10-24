//! The Dock badge through AppKit: gpui exposes no badge, so the tile is dressed by Cocoa.

use objc::{class, msg_send, runtime::Object, sel, sel_impl};

/// Sets the Dock badge to `label`; none takes it away.
pub fn set(label: Option<&str>) {
    // SAFETY: NSApp and its dock tile are AppKit's, read on the main thread, where gpui renders.
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let tile: *mut Object = msg_send![app, dockTile];
        let shown: *mut Object = match label {
            Some(label) => {
                let bytes = label.as_bytes();
                let text: *mut Object = msg_send![class!(NSString), alloc];
                msg_send![text, initWithBytes: bytes.as_ptr() length: bytes.len() encoding: 4u64]
            }
            None => std::ptr::null_mut(),
        };
        let _: () = msg_send![tile, setBadgeLabel: shown];
    }
}
