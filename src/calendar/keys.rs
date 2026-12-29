//! Where the calendar accounts' passwords and sign-ins are kept: the system's keychain,
//! through the engine's functions for the mail accounts' passwords.
//!
//! The engine keeps a password only under a name like a mail account's id: at most 16
//! hexadecimal digits (`mirador_core::mail::is_account_id`). A calendar account's id is not
//! one, so its name here is 16 digits of a hash of it. A mail account's id has 12, so the
//! two never meet.

use mirador_core::servers::{forget_password, store_password, stored_password};
use sha2::{Digest as _, Sha256};

/// Blocking: the keychain may ask the user.
pub trait Keys: Send + Sync {
    /// The password of a calendar account, or its sign-in on the provider's page.
    fn password(&self, source: &str) -> anyhow::Result<Option<String>>;
    fn keep(&self, source: &str, password: &str) -> anyhow::Result<()>;
    fn forget(&self, source: &str);
    /// The password of a mail account, for its calendars.
    fn of_mail(&self, account: &str) -> anyhow::Result<Option<String>>;
    /// The sign-in of a mail account that signed in on Microsoft's page. Only read: its mail
    /// renews it.
    fn microsoft_of_mail(&self, account: &str) -> anyhow::Result<Option<String>>;
}

/// The system's keychain, where the mail accounts' passwords are too.
pub struct Keychain;

/// The most characters kept under one name. Windows takes 2560 bytes, at two or four a
/// character, and a sign-in of Microsoft's is longer than that; elsewhere it fits whole.
/// Tests split as Windows does.
const PART: usize = if cfg!(any(windows, test)) {
    600
} else {
    usize::MAX
};

/// What part `at` of a calendar account's password is under.
fn name(source: &str, at: usize) -> String {
    let hash = Sha256::digest(format!("calendar-{source}/{at}"));
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Forgets the parts from `at` on.
fn forget_from(source: &str, mut at: usize) {
    while PART != usize::MAX && matches!(stored_password(&name(source, at)), Ok(Some(_))) {
        forget_password(&name(source, at));
        at += 1;
    }
}

impl Keys for Keychain {
    fn password(&self, source: &str) -> anyhow::Result<Option<String>> {
        let Some(mut whole) = stored_password(&name(source, 0))? else {
            return Ok(None);
        };
        // A full part may have another after it.
        let (mut at, mut last) = (1, whole.chars().count());
        while last == PART {
            let Some(part) = stored_password(&name(source, at))? else {
                break;
            };
            last = part.chars().count();
            whole.push_str(&part);
            at += 1;
        }
        Ok(Some(whole))
    }

    fn keep(&self, source: &str, password: &str) -> anyhow::Result<()> {
        let all: Vec<char> = password.chars().collect();
        let mut parts = 0;
        for part in all.chunks(PART) {
            store_password(&name(source, parts), &part.iter().collect::<String>())?;
            parts += 1;
        }
        // Those of a longer one before it.
        forget_from(source, parts);
        Ok(())
    }

    fn forget(&self, source: &str) {
        forget_password(&name(source, 0));
        forget_from(source, 1);
    }

    fn of_mail(&self, account: &str) -> anyhow::Result<Option<String>> {
        stored_password(account)
    }

    fn microsoft_of_mail(&self, account: &str) -> anyhow::Result<Option<String>> {
        mirador_core::microsoft::stored_refresh_token(account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calendar_accounts_password_is_kept_in_the_keychain() {
        crate::folders::sandbox();
        let kept = |source: &str| Keychain.password(source).unwrap();
        // As the engine names them, one of each kind.
        for source in ["dav-901", "microsoft-902", "google-903", "dav-1234567890"] {
            assert_eq!(kept(source), None);
            Keychain.keep(source, "sécret").unwrap();
            assert_eq!(kept(source).as_deref(), Some("sécret"));
        }
        Keychain.forget("dav-901");
        assert_eq!(kept("dav-901"), None);
        assert_eq!(kept("microsoft-902").as_deref(), Some("sécret"));
    }

    #[test]
    fn a_long_sign_in_is_kept_in_parts_and_none_is_left_behind() {
        crate::folders::sandbox();
        let kept = || Keychain.password("long").unwrap();
        for length in [PART * 3 + 7, PART * 2, PART + 1, PART, 5] {
            let sign_in: String = ('a'..='z').cycle().take(length).collect();
            Keychain.keep("long", &sign_in).unwrap();
            assert_eq!(kept().as_deref(), Some(sign_in.as_str()), "{length}");
        }
        Keychain.keep("long", &"x".repeat(PART * 3)).unwrap();
        Keychain.forget("long");
        assert_eq!(kept(), None);
        for at in 0..4 {
            assert_eq!(stored_password(&name("long", at)).unwrap(), None);
        }
    }

    #[test]
    fn a_mail_accounts_password_opens_its_calendars() {
        crate::folders::sandbox();
        store_password("0123456789ab", "mail").unwrap();
        let found = Keychain.of_mail("0123456789ab").unwrap();
        assert_eq!(found.as_deref(), Some("mail"));
    }
}
