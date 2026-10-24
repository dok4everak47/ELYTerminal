//! The Dock badge through AppKit: gpui exposes no badge, so the tile is dressed by Cocoa.

use objc::{class, msg_send, runtime::Object, sel, sel_impl};

/// UTF-8, as `NSString` names it in `initWithBytes:length:encoding:`.
const UTF8: u64 = 4;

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
                let text: *mut Object = msg_send![text, initWithBytes: bytes.as_ptr()
                    length: bytes.len()
                    encoding: UTF8];
                text
            }
            None => std::ptr::null_mut(),
        };
        // The tile keeps the label it is given, so the string this call made goes once set.
        let _: () = msg_send![tile, setBadgeLabel: shown];
        if !shown.is_null() {
            let _: () = msg_send![shown, release];
        }
    }
}
