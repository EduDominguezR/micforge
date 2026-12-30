mod detection;
mod download;
mod install;
pub use detection::{default_render_id, detect, detect_for_ui, write_probe, CableState, Report};

// Falta vincular la operación elevada al paquete verificado completo (F7).
pub const CABLE_INSTALL_ENABLED: bool = false;
pub const MANUAL_SETUP: &str = "Si ya lo tienes instalado, no lo reinstales: pulsa Actualizar. Instala solo si no aparece \"CABLE Input\" en Sonido.";

pub fn open_official_page() -> Result<(), String> {
    open(windows::core::w!("https://vb-audio.com/Cable/"))
}

pub fn open_sound() -> Result<(), String> {
    open(windows::core::w!("mmsys.cpl"))
}

fn open(target: windows::core::PCWSTR) -> Result<(), String> {
    use windows::{
        core::w,
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let result = unsafe { ShellExecuteW(None, w!("open"), target, None, None, SW_SHOWNORMAL) };
    if result.0 as isize <= 32 {
        return Err("Windows no pudo abrir la página o el panel de Sonido.".into());
    }
    Ok(())
}

use std::sync::atomic::{AtomicBool, Ordering};
static SETUP_RUNNING: AtomicBool = AtomicBool::new(false);

pub struct SetupLease;

impl SetupLease {
    pub fn acquire() -> Option<Self> {
        SETUP_RUNNING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()?;
        Some(Self)
    }
}

impl Drop for SetupLease {
    fn drop(&mut self) {
        SETUP_RUNNING.store(false, Ordering::Release);
    }
}

#[cfg(test)]
#[test]
fn setup_lease_stays_held_after_a_rejected_acquisition() {
    let lease = SetupLease::acquire().unwrap();
    assert!(SetupLease::acquire().is_none());
    assert!(SetupLease::acquire().is_none());
    drop(lease);
    assert!(SetupLease::acquire().is_some());
}

#[allow(unused_imports)]
pub use download::{fetch_package, selftest, verify_hash, Package, PACK45_SHA256};
#[allow(unused_imports)]
pub use install::{
    cable_helper, install_with_status, post_reboot_recovery, reboot_now, uninstall,
    OFFLINE_SIGNATURE_NOTICE, REBOOT_REQUIRED,
};
