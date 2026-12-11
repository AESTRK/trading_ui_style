//! HDR des fenêtres egui. Ne touche jamais les Réglages Système du Mac :
//! seulement le profil couleur des `NSWindow` de ce processus.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::palette_config::{self, WindowHdr};

const HDR_UNKNOWN: u8 = 0;
const HDR_OFF: u8 = 1;
const HDR_SYSTEM: u8 = 2;

static LAST_APPLIED: AtomicU8 = AtomicU8::new(HDR_UNKNOWN);

/// À appeler sur le thread UI, une fois par frame. Les nouvelles fenêtres du processus
/// (dialogs) reçoivent le même réglage.
pub fn apply_window_hdr() {
    let mode = palette_config::window_hdr();
    let code = match mode {
        WindowHdr::Off => HDR_OFF,
        WindowHdr::System => HDR_SYSTEM,
    };
    let previous = LAST_APPLIED.swap(code, Ordering::Relaxed);
    match mode {
        WindowHdr::Off => apply_macos(true),
        WindowHdr::System => {
            if previous == HDR_OFF {
                apply_macos(false);
            }
        }
    }
}

#[cfg(target_os = "macos")]
use objc2_app_kit::{NSApplication, NSColorSpace, NSWindow};
#[cfg(target_os = "macos")]
use objc2_foundation::MainThreadMarker;

#[cfg(target_os = "macos")]
fn apply_macos(force_srgb: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let windows = app.windows();
    for window in windows.iter() {
        tag_window(window, force_srgb);
    }
}

#[cfg(target_os = "macos")]
fn tag_window(window: &NSWindow, force_srgb: bool) {
    unsafe {
        if force_srgb {
            let srgb = NSColorSpace::sRGBColorSpace();
            window.setColorSpace(Some(&srgb));
        } else {
            window.setColorSpace(None);
        }
        let Some(view) = window.contentView() else {
            return;
        };
        view.setWantsExtendedDynamicRangeOpenGLSurface(false);
        if !force_srgb {
            return;
        }
        if let Some(layer) = view.layer() {
            layer.setWantsExtendedDynamicRangeContent(false);
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn apply_macos(_force_srgb: bool) {}
