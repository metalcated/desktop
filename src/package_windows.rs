//! Mirador installed as a Windows package (MSIX, `windows/msix/`): what the Microsoft Store
//! installs. Windows then puts the program, updates it and takes it away as a whole, and
//! gives it an identity of its own. The same mirador.exe is in the package and in the
//! installer, so each is told apart while it runs (`app_id`).
//!
//! What differs in a package:
//! - **Registered by the manifest** (`windows/msix/AppxManifest.xml`): Mirador's name and
//!   icon, its `mailto:` and `mirador:` links, `.eml` files and the class its toasts call.
//!   What a packaged program writes to those registry keys only it can see, so it doesn't
//!   (`notify_windows::register`).
//! - **Its folders** are the package's own (`folders`). In `%APPDATA%` Windows keeps a
//!   package's new files somewhere else and shows them there to the package alone: a toast's
//!   picture, which Windows reads itself, would be missing.
//! - **Opening at login** is a startup task Windows keeps (`opens_at_login`), not the Run key.
//! - **Updates** are the Store's: there is no uninstaller beside the program, which is how
//!   `update_windows` knows it has nothing to replace.
//! - **The assistants' helper** is started by its alias (`mcp::connect`): no other program
//!   may start one from the package's own folder.

use std::path::PathBuf;
use std::sync::OnceLock;

use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Storage::ApplicationData;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::GetCurrentApplicationUserModelId;
use windows::core::{HSTRING, PWSTR};

/// The startup task's id in `windows/msix/AppxManifest.xml`.
const STARTUP_TASK: &str = "MiradorAtLogin";

/// The id Windows gave this Mirador by its package (`<package family>!Mirador`). `None` when
/// it was not started from one: installed by the installer, portable, or a build's.
pub fn app_id() -> Option<&'static str> {
    static ID: OnceLock<Option<String>> = OnceLock::new();
    ID.get_or_init(|| {
        // Windows' own limit is 130 (APPLICATION_USER_MODEL_ID_MAX_LENGTH).
        let mut buffer = [0u16; 160];
        let mut length = buffer.len() as u32;
        // SAFETY: the buffer and its length in characters live through the call.
        let found = unsafe {
            GetCurrentApplicationUserModelId(&mut length, Some(PWSTR(buffer.as_mut_ptr())))
        };
        // The length counts the zero at the end.
        let text = buffer.get(..(length as usize).saturating_sub(1))?;
        (found == ERROR_SUCCESS).then(|| String::from_utf16_lossy(text))
    })
    .as_deref()
}

/// Mirador's folders in the package's own: for settings and the encrypted stores, and for
/// what can be downloaded again. `None` when this is not a package. Windows deletes both when
/// Mirador is uninstalled.
#[cfg_attr(test, allow(dead_code))]
pub fn folders() -> Option<&'static (PathBuf, PathBuf)> {
    static FOLDERS: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    FOLDERS
        .get_or_init(|| {
            app_id()?;
            let found = ApplicationData::Current().and_then(|own| {
                let data = own.LocalFolder()?.Path()?;
                let cache = own.LocalCacheFolder()?.Path()?;
                Ok((data, cache))
            });
            match found {
                Ok((data, cache)) => Some((
                    PathBuf::from(data.to_os_string()).join("Mirador"),
                    PathBuf::from(cache.to_os_string()).join("Mirador"),
                )),
                Err(error) => {
                    eprintln!("mirador: the package's folders were not found ({error})");
                    None
                }
            }
        })
        .as_ref()
}

/// Runs `ask` on a thread of its own and waits for it: Windows answers a startup task's
/// calls later, and the window's thread must not wait for that inside COM.
fn asked<T: Send + 'static>(
    ask: impl FnOnce(StartupTask) -> windows::core::Result<T> + Send + 'static,
) -> Option<T> {
    std::thread::spawn(move || {
        StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK))
            .and_then(|task| task.join())
            .and_then(ask)
    })
    .join()
    .ok()?
    .map_err(|error| eprintln!("mirador: the startup task did not answer ({error})"))
    .ok()
}

fn is_on(state: StartupTaskState) -> bool {
    state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
}

/// Whether Windows opens this package's Mirador at sign-in.
pub fn opens_at_login() -> bool {
    asked(|task| task.State()).is_some_and(is_on)
}

/// Turns the startup task on or off, and says whether it is now as asked. Once the user has
/// turned it off in Windows' own Settings, only they can turn it on again, so that page is
/// opened for them.
pub fn set_open_at_login(on: bool) -> bool {
    let state = asked(move |task| {
        if on {
            task.RequestEnableAsync()?.join()
        } else {
            task.Disable()?;
            task.State()
        }
    });
    if on && state == Some(StartupTaskState::DisabledByUser) {
        open_settings("ms-settings:startupapps");
    }
    state.is_some_and(|state| is_on(state) == on)
}

/// Opens a page of Windows' Settings; false when it didn't open.
pub fn open_settings(page: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};
    // SAFETY: the strings live through the call; no window is passed.
    let opened = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(page),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Above 32 is success (ShellExecute's own convention).
    opened.0 as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = include_str!("../windows/msix/AppxManifest.xml");

    #[test]
    fn a_test_program_is_no_package() {
        assert_eq!(app_id(), None);
        assert!(folders().is_none());
    }

    #[test]
    fn the_manifest_has_the_startup_task() {
        assert!(MANIFEST.contains(&format!("TaskId=\"{STARTUP_TASK}\"")));
        assert!(MANIFEST.contains(&format!("Parameters=\"{}\"", crate::tray::AT_LOGIN)));
    }
}
