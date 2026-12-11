//! HDR des fenêtres egui. Ne touche jamais les Réglages Système du Mac :
//! seulement le profil couleur des `NSWindow` de ce processus.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::palette_config::{self, WindowHdr};

const HDR_UNKNOWN: u8 = 0;
const HDR_OFF: u8 = 1;
const HDR_ON: u8 = 2;
const HDR_SYSTEM: u8 = 3;

static LAST_APPLIED: AtomicU8 = AtomicU8::new(HDR_UNKNOWN);

/// À appeler sur le thread UI. Les nouvelles fenêtres du processus reçoivent le même réglage.
pub fn apply_window_hdr() {
    let mode = palette_config::window_hdr();
    let code = match mode {
        WindowHdr::Off => HDR_OFF,
        WindowHdr::On => HDR_ON,
        WindowHdr::System => HDR_SYSTEM,
    };
    let previous = LAST_APPLIED.swap(code, Ordering::Relaxed);
    match mode {
        WindowHdr::Off => apply_macos(SurfaceHdr::Off),
        WindowHdr::On => apply_macos(SurfaceHdr::On),
        WindowHdr::System => {
            if previous == HDR_OFF || previous == HDR_ON {
                apply_macos(SurfaceHdr::System);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum SurfaceHdr {
    Off,
    On,
    System,
}

#[cfg(target_os = "macos")]
use objc2_app_kit::{NSApplication, NSColorSpace, NSWindow};
#[cfg(target_os = "macos")]
use objc2_foundation::MainThreadMarker;

#[cfg(target_os = "macos")]
fn apply_macos(mode: SurfaceHdr) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let windows = app.windows();
    for window in windows.iter() {
        tag_window(window, mode);
    }
}

#[cfg(target_os = "macos")]
fn tag_window(window: &NSWindow, mode: SurfaceHdr) {
    unsafe {
        match mode {
            SurfaceHdr::Off => {
                let srgb = NSColorSpace::sRGBColorSpace();
                window.setColorSpace(Some(&srgb));
            }
            SurfaceHdr::On => {
                let extended = NSColorSpace::extendedSRGBColorSpace();
                window.setColorSpace(Some(&extended));
            }
            SurfaceHdr::System => {
                window.setColorSpace(None);
            }
        }
        let Some(view) = window.contentView() else {
            return;
        };
        let edr = matches!(mode, SurfaceHdr::On);
        view.setWantsExtendedDynamicRangeOpenGLSurface(edr);
        if matches!(mode, SurfaceHdr::System) {
            return;
        }
        view.setWantsLayer(true);
        if let Some(layer) = view.layer() {
            layer.setWantsExtendedDynamicRangeContent(edr);
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn apply_macos(_mode: SurfaceHdr) {}
