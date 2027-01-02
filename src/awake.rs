// Hold one idle-sleep request for the lifetime of the option. Neither
// backend asks to keep the display on or generates fake input events.
#[derive(Default)]
pub struct Awake {
    handle: Option<u32>,
    // SetThreadExecutionState is scoped to the calling thread.
    thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl Awake {
    pub fn set(&mut self, enabled: bool) -> Result<(), &'static str> {
        match (enabled, self.handle) {
            (true, None) => {
                self.handle =
                    Some(native::acquire().ok_or("Impossible de garder l’ordinateur éveillé.")?)
            }
            (false, Some(id)) => {
                if !native::release(id) {
                    return Err("Impossible de libérer la demande de veille. Quitte Praline pour la libérer.");
                }
                self.handle = None;
            }
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Awake {
    fn drop(&mut self) {
        let _ = self.set(false);
    }
}

#[cfg(target_os = "macos")]
mod native {
    use core_foundation::{
        base::TCFType,
        string::{CFString, CFStringRef},
    };
    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOPMAssertionCreateWithName(
            kind: CFStringRef,
            level: u32,
            name: CFStringRef,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }
    pub(super) fn acquire() -> Option<u32> {
        let kind = CFString::new("PreventUserIdleSystemSleep");
        let reason = CFString::new(crate::lang::tr("Praline - Garder le Mac éveillé"));
        let mut id = 0;
        // IOPMLib.h defines kIOPMAssertionLevelOn as 255.
        let result = unsafe {
            IOPMAssertionCreateWithName(
                kind.as_concrete_TypeRef(),
                255,
                reason.as_concrete_TypeRef(),
                &mut id,
            )
        };
        (result == 0).then_some(id)
    }
    pub(super) fn release(id: u32) -> bool {
        unsafe { IOPMAssertionRelease(id) == 0 }
    }
}
#[cfg(windows)]
mod native {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };
    pub(super) fn acquire() -> Option<u32> {
        let previous = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        (previous != 0).then_some(previous)
    }
    pub(super) fn release(previous: u32) -> bool {
        unsafe { SetThreadExecutionState(previous | ES_CONTINUOUS) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_preferences_default_to_normal_sleep() {
        let mut cfg: crate::life::Settings = serde_json::from_str(r#"{"sound":false}"#).unwrap();
        assert!(!cfg.awake && !cfg.sound);
        cfg.awake = true;
        let bytes = serde_json::to_vec(&cfg).unwrap();
        assert!(
            serde_json::from_slice::<crate::life::Settings>(&bytes)
                .unwrap()
                .awake
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "briefly holds a real macOS power assertion"]
    fn only_prevents_system_idle_sleep() {
        let count = || {
            let report = std::process::Command::new("/usr/bin/pmset")
                .args(["-g", "assertions"])
                .output()
                .unwrap();
            assert!(report.status.success());
            let owner = format!("pid {}(", std::process::id());
            let text = String::from_utf8_lossy(&report.stdout);
            let mut n = 0;
            for row in text.lines().filter(|row| row.contains(&owner)) {
                assert!(!row.contains("PreventUserIdleDisplaySleep"));
                if row.contains("PreventUserIdleSystemSleep") && row.contains("Praline") {
                    n += 1;
                }
            }
            n
        };
        assert_eq!(count(), 0);
        {
            let mut request = Awake::default();
            request.set(true).unwrap();
            request.set(true).unwrap();
            assert_eq!(count(), 1);
            request.set(false).unwrap();
            request.set(false).unwrap();
            assert_eq!(count(), 0);
            request.set(true).unwrap();
            assert_eq!(count(), 1);
        }
        assert_eq!(count(), 0);
    }
}
