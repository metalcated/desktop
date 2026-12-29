//! Signing in on Microsoft's or Google's own page, for the calendars that only open that
//! way. A sign-in of the calendar's own, beside the mail account's: it asks for the
//! calendars and nothing of the mail, and leaves the mail's as it is. A Microsoft account
//! added for its mail needs none: its own page asks for the calendars too (`with_calendars`).
//!
//! The authorization code flow with PKCE (S256) and a random `state`, in the user's browser,
//! which comes back to a port on this computer alone. What is kept is the refresh token, in
//! the system's keychain; the access tokens it gives stay in memory. Neither is ever logged
//! or put in an error.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mirador_calendar::Url;
use mirador_calendar::book::Kind;
use mirador_calendar::dav::{Failure, Request, Transport};
use mirador_calendar::jiff::{SignedDuration, Timestamp};
use mirador_core::signin_page::{self, Outcome};
use sha2::{Digest as _, Sha256};

/// How long the browser is waited for.
const PATIENCE: Duration = Duration::from_secs(600);
/// Microsoft's permission for the calendars.
const CALENDARS: &str = "https://graph.microsoft.com/Calendars.ReadWrite";
/// An access token this close to its end is not used any more.
const MARGIN: SignedDuration = SignedDuration::from_mins(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Microsoft,
    Google,
}

/// The app as the provider knows it, from its registration there.
#[derive(Clone, PartialEq, Eq)]
pub struct Client {
    pub id: String,
    /// Google gives desktop apps one too, which is no secret: PKCE is what protects the
    /// sign-in.
    pub secret: Option<String>,
}

impl Provider {
    /// Whose page the calendars of `kind` are signed in to on; `None` for all others.
    pub fn of(kind: &Kind) -> Option<Provider> {
        match kind {
            Kind::Microsoft { .. } => Some(Provider::Microsoft),
            Kind::Google { .. } => Some(Provider::Google),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Provider::Microsoft => "Microsoft",
            Provider::Google => "Google",
        }
    }

    /// The registration this copy of the app has, from the same settings as the mail's:
    /// the environment, then `~/.config/mirador/oauth.env`, then the build's own.
    pub fn client(self) -> Option<Client> {
        match self {
            Provider::Microsoft => Some(Client {
                id: setting(
                    "MIRADOR_MICROSOFT_CLIENT_ID",
                    option_env!("MIRADOR_BUILTIN_MICROSOFT_CLIENT_ID"),
                )?,
                secret: None,
            }),
            Provider::Google => Some(Client {
                id: setting(
                    "MIRADOR_GOOGLE_CLIENT_ID",
                    option_env!("MIRADOR_BUILTIN_GOOGLE_CLIENT_ID"),
                )?,
                secret: setting(
                    "MIRADOR_GOOGLE_CLIENT_SECRET",
                    option_env!("MIRADOR_BUILTIN_GOOGLE_CLIENT_SECRET"),
                ),
            }),
        }
    }

    fn page(self) -> &'static str {
        match self {
            Provider::Microsoft => "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            Provider::Google => "https://accounts.google.com/o/oauth2/v2/auth",
        }
    }

    fn tokens(self) -> &'static str {
        match self {
            Provider::Microsoft => "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            Provider::Google => "https://oauth2.googleapis.com/token",
        }
    }

    /// The calendars, who it is, and a sign-in that lasts.
    fn scope(self) -> &'static str {
        match self {
            Provider::Microsoft => {
                "https://graph.microsoft.com/Calendars.ReadWrite https://graph.microsoft.com/User.Read \
offline_access openid email profile"
            }
            Provider::Google => "https://www.googleapis.com/auth/calendar openid email",
        }
    }
}

fn setting(key: &str, built_in: Option<&str>) -> Option<String> {
    let set = |value: String| Some(value.trim().to_string()).filter(|v| !v.is_empty());
    let from_file = || {
        let home = std::env::var_os("HOME")?;
        let path = std::path::Path::new(&home).join(".config/mirador/oauth.env");
        let file = std::fs::read_to_string(path).ok()?;
        file.lines().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim().trim_matches('"').to_string())
        })
    };
    // A test signs in to nothing of the user's.
    if cfg!(test) {
        return None;
    }
    std::env::var(key)
        .ok()
        .and_then(set)
        .or_else(|| from_file().and_then(set))
        .or_else(|| built_in.map(str::to_string).and_then(set))
}

/// Why a sign-in came to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It could not start: no port, or no registration.
    Start,
    /// The user, or their organization, did not allow it on the page.
    Cancelled,
    /// The browser did not come back.
    Late,
    /// A word of the provider's own.
    Said(String),
    Failed(Failure),
}

impl From<Failure> for Trouble {
    fn from(why: Failure) -> Self {
        Trouble::Failed(why)
    }
}

/// What a sign-in gives.
pub struct Tokens {
    pub access: Access,
    /// The one to keep. A renewal may bring a new one in its place.
    pub refresh: Option<String>,
    /// The address that signed in, where the provider says it.
    pub email: Option<String>,
}

/// A key to the calendars for the next hour or so.
#[derive(Clone)]
pub struct Access {
    pub token: String,
    until: Timestamp,
}

impl Access {
    pub fn lasts(&self, now: Timestamp) -> bool {
        self.until > now
    }
}

/// A sign-in the browser has not come back from yet.
pub struct SignIn {
    provider: Provider,
    client: Client,
    /// 127.0.0.1 and, where it could be had on the same port, ::1: "localhost" can be
    /// either in the browser.
    listeners: Vec<TcpListener>,
    redirect: String,
    verifier: String,
    state: String,
    begun: Instant,
}

fn random() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(URL_SAFE_NO_PAD.encode(bytes))
}

fn loopback() -> std::io::Result<Vec<TcpListener>> {
    let mut found = Vec::new();
    for _ in 0..5 {
        let v4 = TcpListener::bind(("127.0.0.1", 0))?;
        let v6 = TcpListener::bind(("::1", v4.local_addr()?.port()));
        let taken = |e: &std::io::Error| e.kind() == std::io::ErrorKind::AddrInUse;
        let again = v6.as_ref().is_err_and(taken);
        found = std::iter::once(v4).chain(v6.ok()).collect();
        if !again {
            break;
        }
    }
    for listener in &found {
        listener.set_nonblocking(true)?;
    }
    Ok(found)
}

/// What a request to the port is.
enum Came {
    /// Not the sign-in: the browser asking for an icon, or someone else.
    Other,
    Cancelled,
    Failed(String),
    Code(String),
}

impl SignIn {
    /// Starts listening, and gives the page to open. `hint` is an address it fills in.
    pub fn start(
        provider: Provider,
        client: Client,
        hint: Option<&str>,
    ) -> Result<(SignIn, String), Trouble> {
        let listeners = loopback().map_err(|_| Trouble::Start)?;
        let port = listeners.first().and_then(|l| l.local_addr().ok());
        let port = port.ok_or(Trouble::Start)?.port();
        // Microsoft takes any port of "localhost"; Google asks for the address itself.
        let host = match provider {
            Provider::Microsoft => "localhost",
            Provider::Google => "127.0.0.1",
        };
        let redirect = format!("http://{host}:{port}");
        let (verifier, state) = random().zip(random()).ok_or(Trouble::Start)?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let mut page = Url::parse(provider.page()).map_err(|_| Trouble::Start)?;
        {
            let mut query = page.query_pairs_mut();
            query
                .append_pair("client_id", &client.id)
                .append_pair("response_type", "code")
                .append_pair("redirect_uri", &redirect)
                .append_pair("scope", provider.scope())
                .append_pair("state", &state)
                .append_pair("code_challenge", &challenge)
                .append_pair("code_challenge_method", "S256");
            match provider {
                // Whoever is signed in to the browser is not always who is meant.
                Provider::Microsoft => query.append_pair("prompt", "select_account"),
                // A refresh token only comes with a consent.
                Provider::Google => query
                    .append_pair("access_type", "offline")
                    .append_pair("prompt", "consent"),
            };
            if let Some(hint) = hint.filter(|h| h.contains('@')) {
                query.append_pair("login_hint", hint);
            }
        }
        Ok((
            SignIn {
                provider,
                client,
                listeners,
                redirect,
                verifier,
                state,
                begun: Instant::now(),
            },
            page.into(),
        ))
    }

    /// The code the browser came back with, if it has by now.
    pub fn code(&self) -> Option<Result<String, Trouble>> {
        for listener in &self.listeners {
            while let Ok((stream, _)) = listener.accept() {
                let page = |outcome| write(&stream, "200 OK", &signin_page::html(outcome));
                match self.came(&stream) {
                    Came::Other => write(&stream, "404 Not Found", "Not found."),
                    Came::Code(code) => {
                        page(Outcome::Connected);
                        return Some(Ok(code));
                    }
                    Came::Cancelled => {
                        page(Outcome::Cancelled);
                        return Some(Err(Trouble::Cancelled));
                    }
                    Came::Failed(why) => {
                        page(Outcome::Cancelled);
                        return Some(Err(Trouble::Said(why)));
                    }
                }
            }
        }
        (self.begun.elapsed() > PATIENCE).then_some(Err(Trouble::Late))
    }

    /// The tokens for the code. Blocking.
    pub fn finish(self, code: &str, transport: &dyn Transport) -> Result<Tokens, Trouble> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.redirect),
            ("code_verifier", &self.verifier),
        ];
        let tokens = ask(transport, self.provider, &self.client, &form)?;
        // One that ends within the hour is none.
        if tokens.refresh.is_none() {
            return Err(Failure::SignIn.into());
        }
        Ok(tokens)
    }

    fn came(&self, stream: &TcpStream) -> Came {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut line = String::new();
        // The first line of the request, at most 8 KB of it.
        if BufReader::new(stream.take(8 * 1024))
            .read_line(&mut line)
            .is_err()
        {
            return Came::Other;
        }
        let mut words = line.split_whitespace();
        let (Some("GET"), Some(target)) = (words.next(), words.next()) else {
            return Came::Other;
        };
        let Ok(url) = Url::parse(&format!("http://localhost{target}")) else {
            return Came::Other;
        };
        let said = |name: &str| {
            let found = url.query_pairs().find(|(key, _)| key == name);
            found
                .map(|(_, value)| value.into_owned())
                .filter(|v| !v.is_empty())
        };
        if url.path() != "/" || said("state").as_deref() != Some(&self.state) {
            return Came::Other;
        }
        match (said("error"), said("code")) {
            (Some(error), _) if error == "access_denied" => Came::Cancelled,
            (Some(error), _) => Came::Failed(plain(&error)),
            (None, Some(code)) => Came::Code(code),
            (None, None) => Came::Other,
        }
    }
}

/// A provider's own word for what went wrong, and nothing but a word.
fn plain(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' '))
        .take(60)
        .collect()
}

fn write(mut stream: &TcpStream, status: &str, page: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
Cache-Control: no-store\r\nContent-Security-Policy: {}\r\nX-Content-Type-Options: nosniff\r\n\
Referrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len(),
        signin_page::POLICY,
    );
}

/// The page a mail account signs in to Microsoft on (`microsoft::SignIn::start`), asking for
/// its calendars too, so that they come with its mail. The engine asks only for the mail.
pub fn with_calendars(page: &str) -> String {
    let Ok(mut page) = Url::parse(page) else {
        return page.to_string();
    };
    let asked: Vec<(String, String)> = page.query_pairs().into_owned().collect();
    page.query_pairs_mut()
        .clear()
        .extend_pairs(asked.into_iter().map(|(key, value)| match key.as_str() {
            "scope" => (key, format!("{value} {CALENDARS}")),
            _ => (key, value),
        }));
    page.into()
}

/// New access with the refresh token kept. `SignIn` when it is no good any more. Blocking.
pub fn renew(
    transport: &dyn Transport,
    provider: Provider,
    client: &Client,
    refresh: &str,
) -> Result<Tokens, Failure> {
    let form = [("grant_type", "refresh_token"), ("refresh_token", refresh)];
    ask(transport, provider, client, &form)
}

fn ask(
    transport: &dyn Transport,
    provider: Provider,
    client: &Client,
    form: &[(&str, &str)],
) -> Result<Tokens, Failure> {
    let mut body = url::form_urlencoded::Serializer::new(String::new());
    body.append_pair("client_id", &client.id);
    if let Some(secret) = &client.secret {
        body.append_pair("client_secret", secret);
    }
    if provider == Provider::Microsoft {
        body.append_pair("scope", provider.scope());
    }
    body.extend_pairs(form);
    let response = transport
        .send(&Request {
            method: "POST",
            url: provider.tokens().to_string(),
            headers: vec![(
                "Content-Type",
                "application/x-www-form-urlencoded".to_string(),
            )],
            body: Some(body.finish()),
        })
        .map_err(Failure::Offline)?;
    let said: serde_json::Value = serde_json::from_slice(&response.body).unwrap_or_default();
    match response.status {
        200 => {}
        408 | 429 | 500..=599 => return Err(Failure::Later(response.status)),
        status => {
            return Err(match said["error"].as_str() {
                // Taken back, run out, or asking for more than it was given for.
                Some(
                    "invalid_grant"
                    | "interaction_required"
                    | "consent_required"
                    | "login_required",
                ) => Failure::SignIn,
                error => Failure::Refused(status, plain(error.unwrap_or_default())),
            });
        }
    }
    let text = |name: &str| said[name].as_str().filter(|s| !s.is_empty());
    let token = text("access_token").ok_or(Failure::SignIn)?.to_string();
    let seconds = said["expires_in"].as_i64().unwrap_or(3600);
    let until = Timestamp::now()
        .checked_add(SignedDuration::from_secs(seconds) - MARGIN)
        .map_err(|_| Failure::SignIn)?;
    Ok(Tokens {
        access: Access { token, until },
        refresh: text("refresh_token").map(str::to_string),
        email: text("id_token").and_then(address),
    })
}

/// The address in an ID token. Its signature is not checked: it came from the provider's own
/// server a moment ago, and only names the account.
fn address(token: &str) -> Option<String> {
    let claims = token.split('.').nth(1)?;
    let claims = URL_SAFE_NO_PAD.decode(claims.trim_end_matches('=')).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&claims).ok()?;
    let email = claims["email"].as_str()?.trim();
    email.contains('@').then(|| email.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mail_accounts_page_asks_for_its_calendars_too() {
        let config = mirador_core::microsoft::Config::new("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0");
        let hint = Some("ann+x@example.com");
        let sign_in = mirador_core::microsoft::SignIn::start(&config.unwrap(), hint);
        let (_, page) = sign_in.unwrap();
        let both = with_calendars(&page);
        let asked = |page: &str| -> Vec<(String, String)> {
            let page = Url::parse(page).unwrap();
            page.query_pairs().into_owned().collect()
        };
        let (mail, both) = (asked(&page), asked(&both));
        assert_eq!(mail.len(), both.len());
        for ((name, was), (same, now)) in mail.iter().zip(&both) {
            assert_eq!(name, same);
            if name == "scope" {
                assert!(was.contains("IMAP") && !was.contains("Calendars"), "{was}");
                assert_eq!(*now, format!("{was} {CALENDARS}"));
            } else {
                assert_eq!(was, now);
            }
        }
    }
}
