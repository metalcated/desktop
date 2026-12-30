//! Mirador as the mail app on Windows: which app opens `mailto:` links, and the way to make
//! it Mirador.
//!
//! - **Registered by the installer.** `windows/installer.iss` writes, for this user
//!   (`HKCU`), the `Mirador.Url.mailto` ProgID that starts `mirador.exe "<link>"`, Mirador's
//!   Capabilities under `Software\Clients\Mail\Mirador` (its `mailto` URL association), and
//!   the `Mirador` value under `Software\RegisteredApplications` that lists it in Windows'
//!   default apps. A copy that was not installed has none of these, and Settings leaves the
//!   row out.
//! - **Chosen in Windows Settings.** Since Windows 10 an app cannot make itself the default:
//!   Windows keeps the choice (`UserChoice`) under a hash only its own Settings writes. So
//!   Make default opens Settings › Apps › Default apps on Mirador's page, and the row reads the
//!   choice again when Mirador's Settings window is back in front.
//! - **From a package** (`package_windows`) the manifest lists Mirador there instead, under
//!   the package's id, and that id says whether the chosen app is this one.

/// The ProgID a `mailto:` link opens Mirador through (`windows/installer.iss`).
const PROG_ID: &str = "Mirador.Url.mailto";

/// Mirador's name under `RegisteredApplications`: the one Windows' default apps know it by.
#[cfg(target_os = "windows")]
const REGISTERED_NAME: &str = "Mirador";

/// Windows' default apps, on Mirador's page (its apps for this user: `registeredAppUser`,
/// as the installer registers it under `HKCU`).
const SETTINGS_PAGE: &str = "ms-settings:defaultapps?registeredAppUser=Mirador";

/// The same page for a package, by the id Windows gave it.
fn package_page(app_id: &str) -> String {
    format!("ms-settings:defaultapps?registeredAUMID={app_id}")
}

/// Whether the ProgID Windows opens `mailto:` links with is Mirador's.
fn is_ours(prog_id: &str) -> bool {
    prog_id.trim().eq_ignore_ascii_case(PROG_ID)
}

#[cfg(target_os = "windows")]
pub use platform::{default_mail_app, installed, make_default_mail_app};

#[cfg(target_os = "windows")]
mod platform {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::Win32::UI::Shell::{
        ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_APPID, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW,
    };
    use windows::core::{HSTRING, PWSTR, w};

    use super::{PROG_ID, REGISTERED_NAME, SETTINGS_PAGE, is_ours, package_page};
    use crate::integration::MailApp;
    use crate::package_windows;

    /// Where Windows keeps the user's choice of app for `mailto:` links.
    const USER_CHOICE: &str =
        "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\mailto\\UserChoice";

    /// Whether the installer, or the package, registered Mirador with Windows' default apps for
    /// this user.
    pub fn installed() -> bool {
        package_windows::app_id().is_some()
            || read_text("Software\\RegisteredApplications", REGISTERED_NAME)
                .is_some_and(|capabilities| !capabilities.is_empty())
    }

    /// The app that opens `mailto:` links. Blocking: off the main thread.
    pub fn default_mail_app() -> Option<MailApp> {
        let ours = match package_windows::app_id() {
            Some(id) => opens_mail(ASSOCSTR_APPID).is_some_and(|app| app.eq_ignore_ascii_case(id)),
            None => read_text(USER_CHOICE, "ProgId").is_some_and(|chosen| is_ours(&chosen)),
        };
        Some(MailApp {
            ours,
            name: if ours {
                "Mirador".into()
            } else {
                friendly_name().unwrap_or_default()
            },
        })
    }

    /// Opens Windows' default apps on Mirador's page, where the user picks it for email:
    /// Windows lets no app make itself the default. Done once Settings is open.
    pub fn make_default_mail_app() -> futures::channel::oneshot::Receiver<Result<(), String>> {
        let (done, answer) = futures::channel::oneshot::channel();
        let page = package_windows::app_id().map_or(SETTINGS_PAGE.into(), package_page);
        let made = if package_windows::open_settings(&page) {
            Ok(())
        } else {
            Err("Windows Settings did not open".into())
        };
        done.send(made).ok();
        answer
    }

    /// The name Windows shows for the app that opens `mailto:` links ("Outlook", "Mail"),
    /// if one does.
    fn friendly_name() -> Option<String> {
        // Mirador's ProgID by another route (no UserChoice yet): its name, not a stranger's.
        opens_mail(ASSOCSTR_FRIENDLYAPPNAME).filter(|name| !name.eq_ignore_ascii_case(PROG_ID))
    }

    /// What Windows says of the app that opens `mailto:` links, if one does.
    fn opens_mail(what: ASSOCSTR) -> Option<String> {
        let mut buffer = [0u16; 260];
        let mut length = buffer.len() as u32;
        // SAFETY: the buffer's length is given in characters, as the call takes it.
        let found = unsafe {
            AssocQueryStringW(
                ASSOCF_IS_PROTOCOL,
                what,
                w!("mailto"),
                w!("open"),
                Some(PWSTR(buffer.as_mut_ptr())),
                &mut length,
            )
        };
        if found.is_err() {
            return None;
        }
        Some(text_of(&buffer)).filter(|text| !text.is_empty())
    }

    /// A text value under `HKEY_CURRENT_USER`, if it is there (and fits a short value).
    fn read_text(key: &str, name: &str) -> Option<String> {
        let mut buffer = [0u16; 512];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: the strings live through the call; the size is the buffer's, in bytes.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        (read == ERROR_SUCCESS).then(|| text_of(&buffer))
    }

    /// The text before the first NUL.
    fn text_of(buffer: &[u16]) -> String {
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_miradors_prog_id_is_ours() {
        assert!(is_ours("Mirador.Url.mailto"));
        assert!(is_ours("mirador.url.MAILTO"));
        assert!(!is_ours("Outlook.URL.mailto.15"));
        assert!(!is_ours("Thunderbird.Url.mailto"));
        assert!(!is_ours("Mirador.Url.mailto.old"));
        assert!(!is_ours(""));
    }

    #[test]
    fn a_package_has_its_own_page_in_default_apps() {
        assert_eq!(
            package_page("metalcated.dev.MiradorMail_x!Mirador"),
            "ms-settings:defaultapps?registeredAUMID=metalcated.dev.MiradorMail_x!Mirador"
        );
    }

    #[test]
    fn make_default_opens_miradors_page_in_default_apps() {
        assert_eq!(
            SETTINGS_PAGE,
            "ms-settings:defaultapps?registeredAppUser=Mirador"
        );
        // The name Settings is asked for is the one the installer registers.
        let installer = include_str!("../windows/installer.iss");
        assert!(installer.contains("ValueName: \"Mirador\""));
        assert!(installer.contains(&format!("ValueData: \"{PROG_ID}\"")));
        assert!(installer.contains(&format!("Subkey: \"Software\\Classes\\{PROG_ID}\"")));
    }
}
