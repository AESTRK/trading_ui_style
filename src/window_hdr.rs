//! HDR des fenêtres egui. Ne touche jamais les Réglages Système du Mac :
//! seulement le profil couleur des `NSWindow` de ce processus.
//!
//! AppKit n’est touché que quand le mode change, ou quand une fenêtre nouvelle
//! apparaît (au plus toutes les 500 ms). `setColorSpace` à chaque frame faisait
//! sauter le rendu.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;

use crate::palette_config::{self, WindowHdr};

const HDR_UNKNOWN: u8 = 0;
const HDR_OFF: u8 = 1;
const HDR_ON: u8 = 2;
const HDR_SYSTEM: u8 = 3;

const RESCAN: Duration = Duration::from_millis(500);

struct HdrState {
    mode: u8,
    tagged: HashSet<isize>,
    scanned: Option<Instant>,
}

static STATE: Lazy<Mutex<HdrState>> = Lazy::new(|| {
    Mutex::new(HdrState {
        mode: HDR_UNKNOWN,
        tagged: HashSet::new(),
        scanned: None,
    })
});

/// À appeler sur le thread UI. Ne retouche pas une fenêtre déjà marquée.
pub fn apply_window_hdr() {
    let mode = palette_config::window_hdr();
    let code = match mode {
        WindowHdr::Off => HDR_OFF,
        WindowHdr::On => HDR_ON,
        WindowHdr::System => HDR_SYSTEM,
    };
    let Ok(mut state) = STATE.lock() else {
        return;
    };
    let changed = state.mode != code;
    let due = state.scanned.is_none_or(|t| t.elapsed() >= RESCAN);
    if !changed && !due {
        return;
    }
    if changed {
        state.tagged.clear();
        state.mode = code;
    }
    state.scanned = Some(Instant::now());
    let surface = match mode {
        WindowHdr::Off => SurfaceHdr::Off,
        WindowHdr::On => SurfaceHdr::On,
        WindowHdr::System => {
            if !changed {
                return;
            }
            SurfaceHdr::System
        }
    };
    let tagged = &mut state.tagged;
    apply_macos(surface, tagged);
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
fn apply_macos(mode: SurfaceHdr, tagged: &mut HashSet<isize>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let windows = app.windows();
    let mut live = HashSet::with_capacity(windows.len());
    for window in windows.iter() {
        let number = unsafe { window.windowNumber() };
        live.insert(number);
        if tagged.contains(&number) && !matches!(mode, SurfaceHdr::System) {
            continue;
        }
        tag_window(window, mode);
        tagged.insert(number);
    }
    tagged.retain(|number| live.contains(number));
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
fn apply_macos(_mode: SurfaceHdr, _tagged: &mut HashSet<isize>) {}
