use windows::{
    core::w,
    Win32::{
        Foundation::HANDLE,
        System::Threading::{
            AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, GetCurrentThread,
            GetThreadPriority, SetThreadPriority, THREAD_PRIORITY, THREAD_PRIORITY_HIGHEST,
        },
    },
};

pub(super) enum Priority {
    Mmcss(HANDLE),
    Fallback(THREAD_PRIORITY),
    Unchanged,
}

impl Priority {
    pub(super) fn acquire() -> Self {
        unsafe {
            if let Ok(handle) = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut 0) {
                return Self::Mmcss(handle);
            }
            let thread = GetCurrentThread();
            let previous = GetThreadPriority(thread);
            if previous == i32::MAX || SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST).is_err() {
                Self::Unchanged
            } else {
                Self::Fallback(THREAD_PRIORITY(previous))
            }
        }
    }
}

impl Drop for Priority {
    fn drop(&mut self) {
        unsafe {
            match *self {
                Self::Mmcss(handle) => {
                    let _ = AvRevertMmThreadCharacteristics(handle);
                }
                Self::Fallback(previous) => {
                    let _ = SetThreadPriority(GetCurrentThread(), previous);
                }
                Self::Unchanged => {}
            }
        }
    }
}
