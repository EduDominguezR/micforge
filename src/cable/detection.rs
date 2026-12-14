use std::{fmt::Write, io, mem::size_of, os::windows::process::CommandExt, process::Command, ptr};
use windows::{
    core::{s, w, GUID, HRESULT, PCWSTR, PROPVARIANT},
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::*,
            FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName},
        },
        Foundation::{
            FreeLibrary, BOOL, ERROR_INVALID_DATA, ERROR_NO_MORE_ITEMS, ERROR_NO_SUCH_DEVINST,
            HMODULE, HWND, RPC_E_CHANGED_MODE, SPAPI_E_NO_SUCH_DEVINST,
        },
        Media::Audio::*,
        System::{
            Com::*,
            LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
            Threading::CREATE_NO_WINDOW,
            Variant::VT_LPWSTR,
        },
    },
};

#[derive(Debug, PartialEq, Eq)]
pub enum CableState {
    Ready,
    DisabledOrHidden,
    Missing,
    Unknown(String),
}

pub struct Report {
    pub state: CableState,
    pub missing_capture: bool,
    pub details: String,
}

struct Endpoint {
    name: String,
    render: bool,
    state: DEVICE_STATE,
}

pub fn detect() -> Report {
    scan(endpoints, driver_present)
}

pub fn write_probe() -> io::Result<()> {
    use std::io::Write as _;
    let report = detect();
    let tag = match report.state {
        CableState::Ready if report.missing_capture => b'W',
        CableState::Ready => b'R',
        CableState::DisabledOrHidden => b'D',
        CableState::Missing => b'M',
        CableState::Unknown(_) => b'U',
    };
    let mut output = io::stdout().lock();
    output.write_all(&[tag])?;
    output.write_all(report.details.as_bytes())
}

pub fn default_render_id() -> Option<String> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        if init != RPC_E_CHANGED_MODE {
            init.ok().ok()?;
        }
        let result = (|| {
            let mm: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).ok()?;
            let device = mm.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let id = device.GetId().ok()?;
            let text = id.to_string().ok();
            CoTaskMemFree(Some(id.0.cast()));
            text
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

pub fn detect_for_ui() -> Report {
    // SetupAPI leaves the trust provider resident even after unloading setupapi.dll.
    // Run the read-only probe in a short-lived copy of MicForge to release those pages.
    let read = || -> Result<Report, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let output = Command::new(exe)
            .arg("--cable-probe")
            .creation_flags(CREATE_NO_WINDOW.0)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!("La comprobación terminó con {}", output.status));
        }
        parse_probe(output.stdout)
    };
    read().unwrap_or_else(|error| Report {
        details: format!("MMDevice y SetupAPI: sin resultado ({error})"),
        state: CableState::Unknown(error),
        missing_capture: false,
    })
}

fn parse_probe(bytes: Vec<u8>) -> Result<Report, String> {
    let mut details = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    let Some(&tag) = details.as_bytes().first() else {
        return Err("La comprobación no devolvió datos.".into());
    };
    let state = match tag {
        b'R' | b'W' => CableState::Ready,
        b'D' => CableState::DisabledOrHidden,
        b'M' => CableState::Missing,
        b'U' => CableState::Unknown(details.lines().last().unwrap_or_default().to_owned()),
        _ => return Err("La comprobación devolvió datos no válidos.".into()),
    };
    details.remove(0);
    Ok(Report {
        state,
        missing_capture: tag == b'W',
        details,
    })
}

fn scan(
    endpoints: impl FnOnce() -> Result<Vec<Endpoint>, String>,
    driver: impl FnOnce() -> Result<bool, String>,
) -> Report {
    let endpoints = endpoints();
    let driver = driver();
    let mut details = String::new();
    let mut render = false;
    let mut capture = false;
    let mut known = false;
    match &endpoints {
        Ok(items) => {
            for ep in items {
                let flow = if ep.render { "render" } else { "capture" };
                let state = match ep.state {
                    DEVICE_STATE_ACTIVE => "activo",
                    DEVICE_STATE_DISABLED => "desactivado",
                    DEVICE_STATE_NOTPRESENT => "no presente",
                    DEVICE_STATE_UNPLUGGED => "desconectado",
                    _ => "desconocido",
                };
                let _ = writeln!(details, "{flow} [{state}, 0x{:x}]: {}", ep.state.0, ep.name);
                if crate::audio::virtual_endpoint(&ep.name, ep.render) {
                    known = true;
                    let active = ep.state == DEVICE_STATE_ACTIVE;
                    render |= ep.render && active;
                    capture |= !ep.render && active;
                }
            }
        }
        Err(error) => {
            let _ = writeln!(details, "MMDevice: {error}");
        }
    }
    match &driver {
        Ok(present) => {
            let _ = writeln!(
                details,
                "SetupAPI (MEDIA): {}",
                if *present {
                    "presente"
                } else {
                    "no encontrado"
                }
            );
        }
        Err(error) => {
            let _ = writeln!(details, "SetupAPI (MEDIA): {error}");
        }
    }
    let state = match (endpoints, driver) {
        (Err(error), _) => CableState::Unknown(format!("MMDevice: {error}")),
        (Ok(_), _) if render => CableState::Ready,
        (_, Err(error)) => CableState::Unknown(format!("SetupAPI: {error}")),
        (_, Ok(present)) if present || known => CableState::DisabledOrHidden,
        _ => CableState::Missing,
    };
    let _ = writeln!(details, "Cable: {state:?}");
    Report {
        missing_capture: state == CableState::Ready && !capture,
        state,
        details,
    }
}

fn endpoints() -> Result<Vec<Endpoint>, String> {
    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }
    let read = || unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        if init != RPC_E_CHANGED_MODE {
            init.ok()?;
        }
        let _com = Com(init.is_ok());
        let mm: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
        let mut items = Vec::new();
        for (flow, render) in [(eRender, true), (eCapture, false)] {
            let list = mm.EnumAudioEndpoints(flow, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
            for i in 0..list.GetCount()? {
                let device = list.Item(i)?;
                let mut state = 0;
                // windows 0.54 types this HRESULT as DEVICE_STATE.
                HRESULT(device.GetState(&mut state).0 as i32).ok()?;
                let store = device.OpenPropertyStore(STGM_READ)?;
                let name = match store.GetValue(&PKEY_Device_FriendlyName) {
                    Ok(value) => property_name(&value)?,
                    Err(error)
                        if state != DEVICE_STATE_ACTIVE.0
                            && (error.code() == HRESULT(ERROR_NO_SUCH_DEVINST.0 as i32)
                                || error.code() == SPAPI_E_NO_SUCH_DEVINST) =>
                    {
                        // A stale endpoint can have a description but no device instance to form its friendly name.
                        let description = store
                            .GetValue(&PKEY_Device_DeviceDesc)
                            .and_then(|value| property_name(&value))
                            .unwrap_or_else(|_| "Sin descripción".into());
                        format!("{description} [nombre no disponible: {}]", error.code())
                    }
                    Err(error) => return Err(error),
                };
                items.push(Endpoint {
                    name,
                    render,
                    state: DEVICE_STATE(state),
                });
            }
        }
        Ok::<_, windows::core::Error>(items)
    };
    read().map_err(|e| e.to_string())
}

fn property_name(value: &PROPVARIANT) -> windows::core::Result<String> {
    // The property store owns the UTF-16 string until the PROPVARIANT is dropped.
    unsafe {
        let data = &value.as_raw().Anonymous.Anonymous;
        if data.vt == VT_LPWSTR.0 {
            let name = PCWSTR(data.Anonymous.pwszVal);
            if !name.is_null() {
                return Ok(String::from_utf16_lossy(name.as_wide()));
            }
        }
    }
    Err(HRESULT::from_win32(ERROR_INVALID_DATA.0).into())
}

fn driver_present() -> Result<bool, String> {
    struct SetupApi(HMODULE);
    impl Drop for SetupApi {
        fn drop(&mut self) {
            let _ = unsafe { FreeLibrary(self.0) };
        }
    }
    type Destroy = unsafe extern "system" fn(HDEVINFO) -> BOOL;
    struct DeviceSet(HDEVINFO, Destroy);
    impl Drop for DeviceSet {
        fn drop(&mut self) {
            unsafe { (self.1)(self.0) };
        }
    }
    let read = || unsafe {
        // SetupAPI is needed only for this scan; don't retain its image in the process.
        let dll = SetupApi(LoadLibraryExW(
            w!("setupapi.dll"),
            None,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?);
        macro_rules! symbol {
            ($name:literal, $ty:ty) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(
                    GetProcAddress(dll.0, s!($name))
                        .ok_or_else(windows::core::Error::from_win32)?,
                )
            };
        }
        let open = symbol!(
            "SetupDiGetClassDevsW",
            unsafe extern "system" fn(
                *const GUID,
                PCWSTR,
                HWND,
                SETUP_DI_GET_CLASS_DEVS_FLAGS,
            ) -> HDEVINFO
        );
        let destroy = symbol!("SetupDiDestroyDeviceInfoList", Destroy);
        let next = symbol!(
            "SetupDiEnumDeviceInfo",
            unsafe extern "system" fn(HDEVINFO, u32, *mut SP_DEVINFO_DATA) -> BOOL
        );
        let property = symbol!(
            "SetupDiGetDeviceRegistryPropertyW",
            unsafe extern "system" fn(
                HDEVINFO,
                *const SP_DEVINFO_DATA,
                SETUP_DI_REGISTRY_PROPERTY,
                *mut u32,
                *mut u8,
                u32,
                *mut u32,
            ) -> BOOL
        );
        let handle = open(
            &GUID_DEVCLASS_MEDIA,
            PCWSTR::null(),
            HWND::default(),
            SETUP_DI_GET_CLASS_DEVS_FLAGS::default(),
        );
        if handle.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }
        let set = DeviceSet(handle, destroy);
        for index in 0.. {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            match next(set.0, index, &mut data).ok() {
                Ok(()) => {}
                Err(e) if e.code() == HRESULT::from_win32(ERROR_NO_MORE_ITEMS.0) => {
                    return Ok(false)
                }
                Err(e) => return Err(e),
            }
            let mut bytes = [0; 4096];
            let mut len = 0;
            match property(
                set.0,
                &data,
                SPDRP_HARDWAREID,
                ptr::null_mut(),
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                &mut len,
            )
            .ok()
            {
                Ok(()) => {}
                Err(e) if e.code() == HRESULT::from_win32(ERROR_INVALID_DATA.0) => continue,
                Err(e) => return Err(e),
            }
            let ids: Vec<_> = bytes
                .get(..len as usize)
                .ok_or_else(|| {
                    windows::core::Error::from(HRESULT::from_win32(ERROR_INVALID_DATA.0))
                })?
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            // HardwareId in the official Pack45 vbMmeCable64_win10.inf (pinned SHA-256).
            if ids
                .split(|&c| c == 0)
                .any(|id| String::from_utf16_lossy(id).eq_ignore_ascii_case("VBAudioVACWDM"))
            {
                return Ok(true);
            }
        }
        Ok(false)
    };
    read().map_err(|e| e.to_string())
}

#[cfg(test)]
#[test]
fn detects_active_render_independently_of_capture_and_driver() {
    let inspect = |name: &str, render, driver| {
        scan(
            || {
                Ok(vec![Endpoint {
                    name: name.into(),
                    render,
                    state: DEVICE_STATE_ACTIVE,
                }])
            },
            || Ok(driver),
        )
    };
    assert_eq!(
        inspect("CABLE Output (VB-Audio Virtual Cable)", false, true).state,
        CableState::DisabledOrHidden
    );
    for name in [
        "2- CABLE Input (VB-Audio Virtual Cable)",
        "Hi-Fi Cable Input",
    ] {
        let report = inspect(name, true, false);
        assert_eq!(report.state, CableState::Ready);
        assert!(report.missing_capture);
    }
    assert_eq!(
        inspect("Salida renombrada", true, true).state,
        CableState::DisabledOrHidden
    );
    assert_eq!(inspect("Altavoces", true, false).state, CableState::Missing);
    assert!(matches!(
        scan(|| Err("fallo".into()), || Ok(false)).state,
        CableState::Unknown(_)
    ));
    assert!(matches!(
        scan(|| Ok(vec![]), || Err("fallo".into())).state,
        CableState::Unknown(_)
    ));
}

#[cfg(test)]
#[test]
fn invalid_probe_never_reports_missing() {
    assert!(parse_probe(vec![]).is_err());
    assert!(parse_probe(b"bad".to_vec()).is_err());
    let ready = parse_probe("WRender: Micrófono".as_bytes().to_vec()).unwrap();
    assert_eq!(ready.state, CableState::Ready);
    assert!(ready.missing_capture);
    assert_eq!(ready.details, "Render: Micrófono");
}
