use crate::Studio;
use i_slint_backend_winit::WinitWindowAccessor;
use slint::{ComponentHandle, Model};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{atomic::Ordering::Relaxed, Arc},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{
                OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
                PROCESS_TERMINATE,
            },
        },
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
            },
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
                NIM_MODIFY, NOTIFYICONDATAW,
            },
            WindowsAndMessaging::*,
        },
    },
};

const TRAY: u32 = WM_APP + 1;
const RESTORE: u32 = WM_APP + 2;

pub(crate) fn copy_text(text: &str) -> windows::core::Result<()> {
    use windows::Win32::{
        Foundation::{GlobalFree, E_OUTOFMEMORY, HANDLE},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
        UI::Input::KeyboardAndMouse::GetActiveWindow,
    };
    let wide: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        OpenClipboard(GetActiveWindow())?;
        let result = (|| {
            let handle = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            let copied = (|| {
                let data = GlobalLock(handle).cast::<u16>();
                if data.is_null() {
                    return Err(E_OUTOFMEMORY.into());
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), data, wide.len());
                let _ = GlobalUnlock(handle);
                EmptyClipboard()?;
                SetClipboardData(13, HANDLE(handle.0 as isize))?; // CF_UNICODETEXT; ownership passes to Windows.
                Ok(())
            })();
            if copied.is_err() {
                let _ = GlobalFree(handle);
            }
            copied
        })();
        let _ = CloseClipboard();
        result
    }
}

pub(crate) enum FirstInstance {
    Restored,
    Terminated,
    AlreadyRunning,
}

pub(crate) fn notify_first_instance() -> FirstInstance {
    unsafe {
        let hwnd = FindWindowW(
            w!("MicForgeDesktopNotifications"),
            w!("MicForge notifications"),
        );
        if hwnd.0 == 0 {
            return FirstInstance::AlreadyRunning;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        let mut result = 0usize;
        let responded = SendMessageTimeoutW(
            hwnd,
            RESTORE,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            2500,
            Some(&mut result),
        );
        if responded.0 != 0 {
            return FirstInstance::Restored;
        }
        if pid != 0 {
            let reply = MessageBoxW(
                None,
                w!("MicForge ya está abierto pero no responde.\n\n¿Deseas terminar la instancia anterior para iniciar una nueva?"),
                w!("MicForge"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            );
            if reply == IDYES {
                if let Ok(proc_handle) =
                    OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid)
                {
                    let terminated = TerminateProcess(proc_handle, 1).is_ok();
                    if terminated {
                        let _ = WaitForSingleObject(proc_handle, 2000);
                    }
                    let _ = CloseHandle(proc_handle);
                    if terminated {
                        return FirstInstance::Terminated;
                    }
                }
            }
        }
        FirstInstance::AlreadyRunning
    }
}
const HOTKEY_ID: i32 = 1;
thread_local! {
    static TASKBAR_CREATED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static STUDIO: RefCell<Option<slint::Weak<Studio>>> = const { RefCell::new(None) };
    static PARAMS: RefCell<Option<Arc<crate::dsp::Parameters>>> = const { RefCell::new(None) };
}

fn current_muted(ui: &Studio) -> bool {
    PARAMS.with(|slot| {
        slot.borrow()
            .as_ref()
            .map_or_else(|| ui.get_muted(), |params| params.mute.load(Relaxed))
    })
}

pub(super) struct Desktop {
    hwnd: HWND,
    tray: bool,
    hotkey: bool,
    muted: bool,
    tray_noticed: bool,
    log_path: PathBuf,
}

impl Desktop {
    pub(super) fn new(
        ui: &Studio,
        params: Arc<crate::dsp::Parameters>,
        log_path: PathBuf,
    ) -> windows::core::Result<Self> {
        let name = w!("MicForgeDesktopNotifications");
        unsafe {
            let module = GetModuleHandleW(None)?;
            let instance = HINSTANCE(module.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_win32());
            }
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                name,
                w!("MicForge notifications"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                instance,
                None,
            );
            if hwnd.0 == 0 {
                return Err(windows::core::Error::from_win32());
            }
            TASKBAR_CREATED.with(|id| id.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
            STUDIO.with(|slot| slot.replace(Some(ui.as_weak())));
            let muted = params.mute.load(Relaxed);
            PARAMS.with(|slot| slot.replace(Some(params)));
            Ok(Self {
                hwnd,
                tray: false,
                hotkey: false,
                muted,
                tray_noticed: false,
                log_path,
            })
        }
    }

    pub(super) fn set_hotkey(&mut self, enabled: bool) -> windows::core::Result<()> {
        if self.hotkey == enabled {
            return Ok(());
        }
        unsafe {
            if enabled {
                RegisterHotKey(
                    self.hwnd,
                    HOTKEY_ID,
                    MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    u32::from(b'M'),
                )?;
            } else {
                UnregisterHotKey(self.hwnd, HOTKEY_ID)?;
            }
        }
        self.hotkey = enabled;
        Ok(())
    }

    pub(super) fn set_tray(&mut self, enabled: bool) -> windows::core::Result<()> {
        if self.tray == enabled {
            return Ok(());
        }
        self.update_icon(if enabled { NIM_ADD } else { NIM_DELETE })?;
        self.tray = enabled;
        Ok(())
    }

    pub(super) fn recover_tray(&mut self, muted: bool) -> bool {
        self.muted = muted;
        if !self.tray {
            return true;
        }
        if self.update_icon(NIM_ADD).is_ok() {
            return true;
        }
        crate::diagnostics::log(
            &self.log_path,
            "recover_tray: falló NIM_ADD tras TaskbarCreated",
        );
        self.tray = false;
        false
    }

    pub(super) fn set_muted(&mut self, muted: bool) -> bool {
        self.muted = muted;
        if !self.tray {
            return true;
        }
        if let Err(err) = self.update_icon(NIM_MODIFY) {
            crate::diagnostics::log(
                &self.log_path,
                &format!("bandeja: NIM_MODIFY falló (muted={muted}): {err}; reintentando NIM_ADD"),
            );
            if let Err(err2) = self.update_icon(NIM_ADD) {
                crate::diagnostics::log(
                    &self.log_path,
                    &format!("bandeja: recuperación NIM_ADD falló (muted={muted}): {err2}"),
                );
                return false;
            }
        }
        true
    }

    pub(super) fn notify_tray_active_once(&mut self) {
        if self.tray_noticed || !self.tray {
            return;
        }
        self.tray_noticed = true;
        let mut icon = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: windows::Win32::UI::Shell::NIIF_INFO,
            ..Default::default()
        };
        let title = "MicForge sigue en la bandeja";
        for (slot, value) in icon.szInfoTitle.iter_mut().zip(title.encode_utf16()) {
            *slot = value;
        }
        let body = "Pulsa derecho en el icono y elige «Salir» para cerrar por completo.";
        for (slot, value) in icon.szInfo.iter_mut().zip(body.encode_utf16()) {
            *slot = value;
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &icon);
        }
    }

    fn update_icon(
        &self,
        action: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE,
    ) -> windows::core::Result<()> {
        let mut icon = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            ..Default::default()
        };
        let caption = if self.muted {
            "MicForge · silenciado"
        } else {
            "MicForge"
        };
        for (slot, value) in icon.szTip.iter_mut().zip(caption.encode_utf16()) {
            *slot = value;
        }
        unsafe {
            if action != NIM_DELETE {
                let module = GetModuleHandleW(None)?;
                let id = if self.muted { 2 } else { 1 };
                icon.hIcon =
                    LoadIconW(HINSTANCE(module.0), windows::core::PCWSTR(id as *const u16))?;
            }
            Shell_NotifyIconW(action, &icon).ok()?;
        }

        Ok(())
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.set_hotkey(false);
        let _ = self.set_tray(false);
        STUDIO.with(|slot| slot.replace(None));
        PARAMS.with(|slot| slot.replace(None));
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub(super) fn restore_ui(ui: &Studio) {
    if ui.show().is_ok() {
        ui.window().with_winit_window(|window| {
            window.set_minimized(false);
            window.focus_window();
        });
        ui.invoke_restore_tray();
    }
}

fn show_menu(hwnd: HWND, ui: &Studio) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let is_muted = current_muted(ui);
        let mute = if is_muted {
            w!("Activar micrófono")
        } else {
            w!("Silenciar micrófono")
        };
        let engine = if ui.get_running() {
            w!("Detener procesamiento")
        } else if ui.get_retrying() {
            w!("Cancelar reintentos")
        } else {
            w!("Iniciar procesamiento")
        };
        let mut labels: Vec<Vec<u16>> = Vec::new();
        let mut presets: Vec<(i32, i32)> = Vec::new();
        let Ok(preset_menu) = CreatePopupMenu() else {
            let _ = DestroyMenu(menu);
            return;
        };
        for (kind, names) in [(0, ui.get_eq_presets()), (1, ui.get_mic_presets())] {
            let header = if kind == 0 { "EQ" } else { "Micrófono" };
            labels.push(
                format!("— {header} —")
                    .encode_utf16()
                    .chain(Some(0))
                    .collect(),
            );
            let _ = AppendMenuW(
                preset_menu,
                MF_STRING | MF_GRAYED,
                0,
                PCWSTR(labels[labels.len() - 1].as_ptr()),
            );
            for (index, name) in names.iter().enumerate() {
                labels.push(format!("{name}").encode_utf16().chain(Some(0)).collect());
                let id = 100 + presets.len();
                presets.push((kind, index as i32));
                let _ = AppendMenuW(
                    preset_menu,
                    MF_STRING,
                    id,
                    PCWSTR(labels[labels.len() - 1].as_ptr()),
                );
            }
        }
        let items = [
            w!("Abrir"),
            engine,
            mute,
            w!("Preset"),
            w!("Reparar"),
            w!("Salir"),
        ];
        let mut point = POINT::default();
        let cmd = if items.into_iter().enumerate().all(|(i, text)| {
            let flags = if i == 3 { MF_POPUP } else { MF_STRING };
            let id = if i == 3 {
                preset_menu.0 as usize
            } else {
                i + 1
            };
            AppendMenuW(menu, flags, id, text).is_ok()
        }) && GetCursorPos(&mut point).is_ok()
        {
            let _ = SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                hwnd,
                None,
            )
            .0
        } else {
            0
        };
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        match cmd {
            1 => restore_ui(ui),
            2 => ui.invoke_toggle_engine(),
            3 => {
                let target = !current_muted(ui);
                ui.invoke_set_muted(target, "bandeja".into());
            }
            5 => ui.invoke_repair(),
            6 => ui.invoke_request_quit(),
            id if id >= 100 => {
                if let Some(&(kind, index)) = presets.get((id - 100) as usize) {
                    ui.invoke_select_preset(kind, index);
                }
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let hotkey = message == WM_HOTKEY && wparam.0 == HOTKEY_ID as usize;
    let restore = message == RESTORE
        || message == TRAY && matches!(lparam.0 as u32, WM_LBUTTONUP | WM_LBUTTONDBLCLK);
    let menu = message == TRAY && lparam.0 as u32 == WM_RBUTTONUP;
    let taskbar_created = TASKBAR_CREATED.with(|id| id.get() != 0 && id.get() == message);
    if hotkey || restore || menu || taskbar_created {
        // Se clona el Weak y se suelta el préstamo antes de registrar el
        // cierre en el bucle de eventos.
        let studio = STUDIO.with(|slot| slot.borrow().clone());
        if let Some(studio) = studio {
            let window = hwnd.0;
            let _ = studio.upgrade_in_event_loop(move |ui| {
                if taskbar_created {
                    ui.invoke_taskbar_created();
                } else if hotkey {
                    let target = !current_muted(&ui);
                    ui.invoke_set_muted(target, "atajo".into());
                } else if menu {
                    show_menu(HWND(window), &ui);
                } else {
                    restore_ui(&ui);
                }
            });
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}
