#![cfg(windows)]

use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{FreeLibrary, HANDLE},
        System::LibraryLoader::{FindResourceW, LoadLibraryExW, LOAD_LIBRARY_AS_DATAFILE},
    },
};

const RT_GROUP_ICON: PCWSTR = PCWSTR(14_usize as *const u16);

#[test]
fn executable_contains_both_tray_icon_groups() {
    let exe = env!("CARGO_BIN_EXE_micforge");
    let path: Vec<_> = OsStr::new(exe).encode_wide().chain([0]).collect();
    let module = unsafe {
        LoadLibraryExW(
            PCWSTR(path.as_ptr()),
            HANDLE::default(),
            LOAD_LIBRARY_AS_DATAFILE,
        )
    }
    .unwrap_or_else(|error| panic!("No se pudo abrir {exe} como datos: {error}"));

    let missing: Vec<_> = [1, 2]
        .into_iter()
        .filter(
            |id| unsafe { FindResourceW(module, PCWSTR(*id as *const u16), RT_GROUP_ICON) }.0 == 0,
        )
        .collect();
    unsafe { FreeLibrary(module) }.expect("No se pudo liberar el EXE de prueba");
    assert!(
        missing.is_empty(),
        "Faltan grupos de iconos {missing:?} en {exe}"
    );
}
