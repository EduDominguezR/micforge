mod download;
mod install;

pub const CABLE_INSTALL_ENABLED: bool = false;
pub const MANUAL_SETUP: &str = "Descarga VB-CABLE desde VB-Audio. Extrae todo el ZIP y ejecuta VBCABLE_Setup_x64.exe como administrador desde la carpeta extraída. Usa Install Driver o Remove Driver según corresponda; después, pulsa Actualizar en MicForge.";

pub fn open_official_page() -> Result<(), String> {
    use windows::{
        core::w,
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("https://vb-audio.com/Cable/"),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err("Abre https://vb-audio.com/Cable/ en tu navegador.".into());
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

use cpal::traits::{DeviceTrait, HostTrait};

/// Un render "CABLE Input" y un capture "CABLE Output" deben existir a la vez.
pub fn installed() -> Result<bool, String> {
    let host = cpal::host_from_id(cpal::HostId::Wasapi).map_err(|e| e.to_string())?;
    let matches = |device: cpal::Device, playback: bool| {
        device
            .name()
            .is_ok_and(|name| crate::audio::virtual_endpoint(&name, playback))
    };
    let output = host
        .output_devices()
        .map_err(|e| e.to_string())?
        .any(|d| matches(d, true));
    let input = host
        .input_devices()
        .map_err(|e| e.to_string())?
        .any(|d| matches(d, false));
    Ok(output && input)
}
