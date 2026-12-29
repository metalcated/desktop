//! CalDAV (RFC 4791): finding an account's calendars, what changed in them, and writing to
//! them. The requests go through the app's `Transport`; nothing here opens a connection.
//!
//! A sign-in goes only over HTTPS, and only to the server it was given for and those of the
//! same site: a server that points somewhere else (`Failure::Elsewhere`) is asked about,
//! never followed with the password.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use roxmltree::Node;
use url::Url;

const DAV: &str = "DAV:";
const CAL: &str = "urn:ietf:params:xml:ns:caldav";
const APPLE: &str = "http://apple.com/ns/ical/";
const SERVER: &str = "http://calendarserver.org/ns/";
/// How many events are asked for at once.
const BATCH: usize = 80;
const MOST_REDIRECTS: usize = 5;

#[derive(Clone, Debug)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Response {
    pub status: u16,
    /// Their names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Sends a request and brings its answer, whatever its status, without following a
/// redirect. An error is no answer at all: offline, no such server, no secure connection.
pub trait Transport: Send + Sync {
    fn send(&self, request: &Request) -> Result<Response, String>;
}

/// Why something was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No answer came.
    Offline(String),
    /// The server is busy or broken for now.
    Later(u16),
    /// The user name or password is not right.
    SignIn,
    /// It is not there (any more).
    Gone,
    /// Someone else changed it in the meantime.
    Changed,
    /// The server said no.
    Refused(u16, String),
    /// The calendars are on another site's server: this address.
    Elsewhere(String),
    /// What answered is no calendar server.
    NoCalendars,
    /// Its calendars cannot repeat an event that way.
    Repeat,
}

impl Failure {
    /// Whether trying again later may work, without anything changed.
    pub fn passes(&self) -> bool {
        matches!(self, Failure::Offline(_) | Failure::Later(_))
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Offline(why) => write!(f, "no answer from the calendar server: {why}"),
            Failure::Later(status) => write!(f, "the calendar server is busy ({status})"),
            Failure::SignIn => write!(f, "the calendar server did not take the sign-in"),
            Failure::Gone => write!(f, "it is no longer on the calendar server"),
            Failure::Changed => write!(f, "it was changed on the calendar server"),
            Failure::Refused(status, said) => {
                write!(f, "the calendar server refused ({status}) {said}")
            }
            Failure::Elsewhere(url) => write!(f, "the calendars are at {url}"),
            Failure::NoCalendars => write!(f, "this is not a calendar server"),
            Failure::Repeat => write!(f, "the calendar server cannot repeat an event like this"),
        }
    }
}

impl std::error::Error for Failure {}

#[derive(Clone)]
pub enum Auth {
    None,
    Password {
        user: String,
        password: String,
    },
    /// An OAuth access token.
    Token(String),
}

/// Never the secret itself.
impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Auth::None => "Auth::None",
            Auth::Password { .. } => "Auth::Password",
            Auth::Token(_) => "Auth::Token",
        })
    }
}

/// An account's place on a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The collection its calendars are in, or the one calendar the address was.
    pub home: String,
    /// The addresses the server knows the user by, for invitations.
    pub emails: Vec<String>,
    /// Whether the server sends invitations and answers itself (RFC 6638).
    pub invites: bool,
}

/// A calendar as the server lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub url: String,
    pub name: String,
    /// `0xrrggbb`.
    pub color: Option<u32>,
    pub order: Option<i32>,
    pub writable: bool,
    /// The collection's state: when it is as it was, nothing in it changed.
    pub ctag: Option<String>,
    pub token: Option<String>,
}

/// An event's file on the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

/// What changed in a calendar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delta {
    pub changed: Vec<File>,
    pub removed: Vec<String>,
    pub token: Option<String>,
}

pub struct Dav {
    transport: Arc<dyn Transport>,
    auth: Auth,
    /// The host the sign-in is for.
    host: String,
}

impl Dav {
    /// `address` is the server the sign-in is for.
    pub fn new(transport: Arc<dyn Transport>, auth: Auth, address: &Url) -> Self {
        let auth = match auth {
            // Google shows an app password in groups of four, and it is copied that way.
            Auth::Password { user, password } if by_app_password(address) => Auth::Password {
                user,
                password: password.split_whitespace().collect(),
            },
            auth => auth,
        };
        Dav {
            transport,
            auth,
            host: address.host_str().unwrap_or_default().to_string(),
        }
    }

    /// Sends a request where it is redirected to, the sign-in with it.
    fn call(
        &self,
        method: &'static str,
        url: &Url,
        headers: &[(&'static str, String)],
        body: Option<String>,
    ) -> Result<(Response, Url), Failure> {
        self.call_as(&self.auth, method, url, headers, body)
    }

    fn call_as(
        &self,
        auth: &Auth,
        method: &'static str,
        url: &Url,
        headers: &[(&'static str, String)],
        body: Option<String>,
    ) -> Result<(Response, Url), Failure> {
        let mut url = url.clone();
        for _ in 0..=MOST_REDIRECTS {
            if !safe(&url) || !related(&self.host, url.host_str().unwrap_or_default()) {
                return Err(Failure::Elsewhere(url.to_string()));
            }
            let mut headers = headers.to_vec();
            match auth {
                Auth::None => {}
                Auth::Password { user, password } => headers.push((
                    "Authorization",
                    format!("Basic {}", STANDARD.encode(format!("{user}:{password}"))),
                )),
                Auth::Token(token) => headers.push(("Authorization", format!("Bearer {token}"))),
            }
            if body.is_some() {
                let kind = if method == "PUT" {
                    "text/calendar; charset=utf-8"
                } else {
                    "application/xml; charset=utf-8"
                };
                headers.push(("Content-Type", kind.to_string()));
            }
            let response = self
                .transport
                .send(&Request {
                    method,
                    url: url.to_string(),
                    headers,
                    body: body.clone(),
                })
                .map_err(Failure::Offline)?;
            let to = matches!(response.status, 301 | 302 | 303 | 307 | 308)
                .then(|| response.header("location"))
                .flatten()
                .and_then(|to| url.join(to).ok());
            match to {
                Some(to) => url = to,
                None => return Ok((response, url)),
            }
        }
        Err(Failure::NoCalendars)
    }

    /// A request answered with a multistatus (207).
    fn ask(
        &self,
        method: &'static str,
        url: &Url,
        depth: &str,
        body: &str,
    ) -> Result<(Vec<Answered>, Option<String>, Url, Response), Failure> {
        let (response, url) = self.call(
            method,
            url,
            &[("Depth", depth.to_string())],
            Some(format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>{body}")),
        )?;
        if response.status != 207 {
            return Err(failure(&response));
        }
        let (answers, token) = multistatus(&response.body)?;
        Ok((answers, token, url, response))
    }

    /// The account's place, from an address the user gave or one its mail server suggests.
    ///
    /// Asked first without the sign-in: a website that is no calendar server says so, and
    /// never sees the password.
    pub fn place(&self, address: &Url) -> Result<Place, Failure> {
        self.placed(address, false)
    }

    /// The place of the account that one calendar's address was given for: where all of its
    /// calendars are.
    pub fn whole_place(&self, calendar: &Url) -> Result<Place, Failure> {
        match self.placed(calendar, true) {
            // It does not say whose it is there: asked where servers say where to begin.
            Err(Failure::NoCalendars) => {
                let usual = calendar.join("/.well-known/caldav");
                self.placed(&usual.map_err(|_| Failure::NoCalendars)?, true)
            }
            place => place,
        }
    }

    fn placed(&self, address: &Url, whole: bool) -> Result<Place, Failure> {
        let depth = [("Depth", "0".to_string())];
        let nothing =
            "<d:propfind xmlns:d=\"DAV:\"><d:prop><d:resourcetype/></d:prop></d:propfind>";
        let (response, address) = self.call_as(
            &Auth::None,
            "PROPFIND",
            address,
            &depth,
            Some(nothing.to_string()),
        )?;
        if !matches!(response.status, 207 | 401) {
            return Err(failure(&response));
        }
        let body = format!(
            "<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"{CAL}\"><d:prop><d:current-user-principal/>\
<d:principal-URL/><d:resourcetype/><c:calendar-home-set/></d:prop></d:propfind>"
        );
        let (answers, _, at, response) = self.ask("PROPFIND", &address, "0", &body)?;
        let invites = |r: &Response| {
            r.headers
                .iter()
                .any(|(k, v)| k == "dav" && v.contains("calendar-auto-schedule"))
        };
        // Google sends them whether or not it says so.
        let mut sends = by_app_password(&address) || invites(&response);
        let Some(own) = answers.first() else {
            return Err(Failure::NoCalendars);
        };
        if own.is_calendar && !whole {
            return Ok(Place {
                home: at.to_string(),
                emails: Vec::new(),
                invites: sends,
            });
        }
        let mut home = own.home.clone();
        let mut emails = Vec::new();
        if let Some(principal) = own.principal.as_ref().and_then(|p| at.join(p).ok()) {
            let body = format!(
                "<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"{CAL}\"><d:prop><c:calendar-home-set/>\
<c:calendar-user-address-set/></d:prop></d:propfind>"
            );
            let (answers, _, _, response) = self.ask("PROPFIND", &principal, "0", &body)?;
            sends |= invites(&response);
            if let Some(user) = answers.into_iter().next() {
                home = user.home.or(home);
                emails = user.emails;
            }
        }
        let home = home.ok_or(Failure::NoCalendars)?;
        let home = at.join(&home).map_err(|_| Failure::NoCalendars)?;
        // Asked of the calendars themselves: some servers say it only there.
        if !sends {
            let (response, _) = self.call("OPTIONS", &home, &[], None)?;
            sends = invites(&response);
        }
        Ok(Place {
            home: home.to_string(),
            emails,
            invites: sends,
        })
    }

    /// The calendars that hold events.
    pub fn calendars(&self, home: &Url) -> Result<Vec<Listed>, Failure> {
        let body = format!(
            "<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"{CAL}\" xmlns:a=\"{APPLE}\" xmlns:s=\"{SERVER}\">\
<d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><a:calendar-order/>\
<c:supported-calendar-component-set/><d:current-user-privilege-set/><s:getctag/>\
<d:sync-token/></d:prop></d:propfind>"
        );
        let (answers, _, at, _) = self.ask("PROPFIND", home, "1", &body)?;
        Ok(answers
            .into_iter()
            .filter(|a| a.is_calendar && a.events)
            .filter_map(|a| {
                let url = at.join(&a.href).ok()?;
                let last = url.path_segments()?.rfind(|s| !s.is_empty())?.to_string();
                Some(Listed {
                    url: url.to_string(),
                    name: a.name.unwrap_or(last),
                    color: a.color,
                    order: a.order,
                    writable: a.writable,
                    ctag: a.ctag,
                    token: a.sync_token,
                })
            })
            .collect())
    }

    /// What changed in `calendar` since `token`, or, without one, against the files known
    /// (`etags`: by address, each with its version).
    pub fn changes(
        &self,
        calendar: &Listed,
        token: Option<&str>,
        etags: &BTreeMap<String, Option<String>>,
    ) -> Result<Delta, Failure> {
        let url = Url::parse(&calendar.url).map_err(|_| Failure::NoCalendars)?;
        if let Some(token) = token {
            match self.since(&url, token, etags) {
                // A token the server no longer has (or never took): everything, compared.
                Err(Failure::Refused(..) | Failure::Gone | Failure::Changed) => {}
                done => return done,
            }
        }
        // Listed before the files are: what changes in between is seen again next time.
        let next = calendar.token.clone();
        let body = format!(
            "<c:calendar-query xmlns:d=\"DAV:\" xmlns:c=\"{CAL}\"><d:prop><d:getetag/></d:prop>\
<c:filter><c:comp-filter name=\"VCALENDAR\"><c:comp-filter name=\"VEVENT\"/></c:comp-filter>\
</c:filter></c:calendar-query>"
        );
        let (answers, _, at, _) = self.ask("REPORT", &url, "1", &body)?;
        let there: BTreeMap<String, Option<String>> = answers
            .into_iter()
            .filter(|a| !a.gone && !a.is_collection)
            .filter_map(|a| Some((href(&at, &a.href)?, a.etag)))
            .collect();
        let asked: Vec<String> = there
            .iter()
            .filter(|(href, etag)| etag.is_none() || etags.get(*href) != Some(etag))
            .map(|(href, _)| href.clone())
            .collect();
        let mut delta = self.files(&url, &asked)?;
        delta
            .removed
            .extend(etags.keys().filter(|h| !there.contains_key(*h)).cloned());
        delta.token = next;
        Ok(delta)
    }

    /// What changed since `token` (RFC 6578).
    fn since(
        &self,
        url: &Url,
        token: &str,
        etags: &BTreeMap<String, Option<String>>,
    ) -> Result<Delta, Failure> {
        let mut token = token.to_string();
        let mut asked = Vec::new();
        let mut removed = Vec::new();
        // A long answer comes in parts, each with the token to go on from.
        for _ in 0..1000 {
            let body = format!(
                "<d:sync-collection xmlns:d=\"DAV:\"><d:sync-token>{}</d:sync-token>\
<d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>",
                xml(&token)
            );
            let (answers, next, at, _) = self.ask("REPORT", url, "0", &body)?;
            let mut more = false;
            for answer in answers {
                let Some(file) = href(&at, &answer.href) else {
                    continue;
                };
                // The calendar's own line says that there is more (507).
                if answer.status == Some(507) {
                    more = true;
                } else if answer.gone {
                    removed.push(file);
                } else if !answer.is_collection
                    && file.trim_end_matches('/') != at.path().trim_end_matches('/')
                    && (answer.etag.is_none() || etags.get(&file) != Some(&answer.etag))
                {
                    asked.push(file);
                }
            }
            let stuck = next.as_ref() == Some(&token);
            token = next.unwrap_or(token);
            if !more || stuck {
                break;
            }
        }
        let mut delta = self.files(url, &asked)?;
        delta.removed.extend(removed);
        delta.token = Some(token);
        Ok(delta)
    }

    /// The files at `hrefs`; those that are gone among the removed.
    fn files(&self, url: &Url, hrefs: &[String]) -> Result<Delta, Failure> {
        let mut delta = Delta::default();
        for batch in hrefs.chunks(BATCH) {
            let list: String = batch
                .iter()
                .map(|h| format!("<d:href>{}</d:href>", xml(h)))
                .collect();
            let body = format!(
                "<c:calendar-multiget xmlns:d=\"DAV:\" xmlns:c=\"{CAL}\"><d:prop><d:getetag/>\
<c:calendar-data/></d:prop>{list}</c:calendar-multiget>"
            );
            let (answers, _, at, _) = self.ask("REPORT", url, "1", &body)?;
            for answer in answers {
                let Some(file) = href(&at, &answer.href) else {
                    continue;
                };
                match answer.ics {
                    Some(ics) => delta.changed.push(File {
                        href: file,
                        etag: answer.etag,
                        ics,
                    }),
                    None if answer.gone => delta.removed.push(file),
                    None => {}
                }
            }
        }
        Ok(delta)
    }

    /// One event's file as it is now.
    pub fn file(&self, url: &Url) -> Result<File, Failure> {
        let (response, at) = self.call("GET", url, &[], None)?;
        if response.status != 200 {
            return Err(failure(&response));
        }
        Ok(File {
            href: at.path().to_string(),
            etag: response.header("etag").map(str::to_string),
            ics: String::from_utf8_lossy(&response.body).into_owned(),
        })
    }

    /// Writes an event's file: a new one (`over` is `None`: never over another's), or over
    /// the version `over`. Its new version, where the server kept it as it was sent.
    pub fn put(
        &self,
        url: &Url,
        ics: &str,
        over: Option<&Option<String>>,
    ) -> Result<Option<String>, Failure> {
        let condition = match over {
            None => vec![("If-None-Match", "*".to_string())],
            Some(Some(etag)) => vec![("If-Match", etag.clone())],
            Some(None) => Vec::new(),
        };
        let (response, _) = self.call("PUT", url, &condition, Some(ics.to_string()))?;
        match response.status {
            200 | 201 | 204 => Ok(response.header("etag").map(str::to_string)),
            _ => Err(failure(&response)),
        }
    }

    pub fn delete(&self, url: &Url, etag: Option<&str>) -> Result<(), Failure> {
        let condition: Vec<_> = etag
            .map(|e| ("If-Match", e.to_string()))
            .into_iter()
            .collect();
        let (response, _) = self.call("DELETE", url, &condition, None)?;
        match response.status {
            200 | 202 | 204 | 404 | 410 => Ok(()),
            _ => Err(failure(&response)),
        }
    }

    /// Makes a calendar in `home`: its address.
    pub fn make(&self, home: &Url, id: &str, name: &str, color: u32) -> Result<String, Failure> {
        let mut at = home.clone();
        if !at.path().ends_with('/') {
            at.set_path(&format!("{}/", home.path()));
        }
        let at = at
            .join(&format!("{id}/"))
            .map_err(|_| Failure::NoCalendars)?;
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><c:mkcalendar xmlns:d=\"DAV:\" xmlns:c=\"{CAL}\" \
xmlns:a=\"{APPLE}\"><d:set><d:prop><d:displayname>{}</d:displayname>\
<a:calendar-color>#{color:06X}FF</a:calendar-color><c:supported-calendar-component-set>\
<c:comp name=\"VEVENT\"/></c:supported-calendar-component-set></d:prop></d:set></c:mkcalendar>",
            xml(name)
        );
        let (response, at) = self.call("MKCALENDAR", &at, &[], Some(body))?;
        match response.status {
            200 | 201 | 207 => Ok(at.to_string()),
            _ => Err(failure(&response)),
        }
    }
}

/// The account's place at the first of `addresses` that has one, with the address it was
/// found from. Otherwise the failure that says the most: a calendar server that would not
/// take the sign-in, before a website that has no calendars.
pub fn find(
    transport: &Arc<dyn Transport>,
    auth: &Auth,
    addresses: &[Url],
) -> Result<(Url, Place), Failure> {
    let mut worst = Failure::NoCalendars;
    let says = |f: &Failure| match f {
        Failure::SignIn => 4,
        Failure::Elsewhere(_) => 3,
        Failure::Later(_) => 2,
        Failure::Offline(_) => 1,
        _ => 0,
    };
    for address in addresses {
        match Dav::new(transport.clone(), auth.clone(), address).place(address) {
            Ok(place) => return Ok((address.clone(), place)),
            Err(failure) if says(&failure) > says(&worst) => worst = failure,
            Err(_) => {}
        }
    }
    Err(worst)
}

/// The addresses to look for an account's calendars at, the likeliest first: the one the
/// user typed (an address, a server's name or an email address), what its mail provider is
/// known to use, and the usual places on `hosts` (its mail server, its domain). For an account at
/// Google only Google's own: its app password is no other server's business.
pub fn addresses(typed: &str, hosts: &[String]) -> Vec<Url> {
    let mut all: Vec<Url> = Vec::new();
    let mut add = |url: Option<Url>| {
        if let Some(url) = url.filter(safe)
            && !all.contains(&url)
        {
            all.push(url);
        }
    };
    let typed = typed.trim();
    let domain = typed.rsplit_once('@').filter(|_| !typed.contains('/'));
    if let Some((_, domain)) = domain {
        if of_google(domain) || hosts.iter().any(|host| of_google(host)) {
            add(of_user(GOOGLE_BY_PASSWORD, typed, "user"));
            return all;
        }
        if let Some(known) = known(domain) {
            add(Url::parse(known).ok());
        }
    } else if !typed.is_empty() {
        let full = match typed.split_once("://") {
            Some(("caldavs" | "webcals", rest)) => format!("https://{rest}"),
            Some(_) => typed.to_string(),
            None => format!("https://{typed}"),
        };
        let url = Url::parse(&full).ok();
        let bare = url.as_ref().is_some_and(|u| u.path() == "/");
        if bare && let Some(url) = &url {
            add(url.join("/.well-known/caldav").ok());
        }
        add(url);
    }
    let own = domain.map(|(_, d)| d.to_string());
    for host in hosts.iter().chain(&own) {
        let host = host.trim().trim_end_matches('.');
        if !host.is_empty() {
            add(Url::parse(&format!("https://{host}/.well-known/caldav")).ok());
        }
    }
    all
}

/// Google's CalDAV server for an app password. The one it has now takes only a sign-in on
/// its own page (`book::GOOGLE`); Google calls this one deprecated.
const GOOGLE_BY_PASSWORD: &str = "https://www.google.com/calendar/dav/";

/// Whether `address` is that of a Google account signed in to with an app password.
pub fn by_app_password(address: &Url) -> bool {
    address.as_str().starts_with(GOOGLE_BY_PASSWORD)
}

/// Whether a mail address's domain, or a mail server, is Google's own.
pub fn of_google(host: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    ["gmail.com", "googlemail.com", "google.com"]
        .iter()
        .any(|own| host == *own || host.ends_with(&format!(".{own}")))
}

/// What Google has at `base` for the account `user`, by its address.
pub(crate) fn of_user(base: &str, user: &str, what: &str) -> Option<Url> {
    let mut url = Url::parse(base).ok()?;
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .push(user)
        .push(what);
    Some(url)
}

/// The calendar servers of mail providers that keep them somewhere their address does not say.
fn known(domain: &str) -> Option<&'static str> {
    Some(match domain.trim().to_ascii_lowercase().as_str() {
        "icloud.com" | "me.com" | "mac.com" => "https://caldav.icloud.com/",
        "fastmail.com" | "fastmail.fm" => "https://caldav.fastmail.com/",
        "yahoo.com" | "ymail.com" | "rocketmail.com" => "https://caldav.calendar.yahoo.com/",
        "mailbox.org" => "https://dav.mailbox.org/",
        "posteo.de" | "posteo.net" | "posteo.org" => "https://posteo.de:8443/",
        "gmx.net" | "gmx.de" | "gmx.at" | "gmx.ch" => "https://caldav.gmx.net/",
        "web.de" => "https://caldav.web.de/",
        "zoho.com" | "zohomail.com" => "https://calendar.zoho.com/",
        _ => return None,
    })
}

/// A calendar by link (`webcal://`, or an https address of an .ics file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    pub body: Vec<u8>,
    pub etag: Option<String>,
}

/// Its file, or `None` when it is as `etag` has it.
pub fn feed(
    transport: &dyn Transport,
    link: &str,
    etag: Option<&str>,
) -> Result<Option<Feed>, Failure> {
    let mut url = feed_address(link).ok_or(Failure::NoCalendars)?;
    for _ in 0..=MOST_REDIRECTS {
        if !safe(&url) {
            return Err(Failure::Elsewhere(url.to_string()));
        }
        let mut headers = vec![("Accept", "text/calendar, */*;q=0.1".to_string())];
        headers.extend(etag.map(|e| ("If-None-Match", e.to_string())));
        let response = transport
            .send(&Request {
                method: "GET",
                url: url.to_string(),
                headers,
                body: None,
            })
            .map_err(Failure::Offline)?;
        match response.status {
            200 => {
                return Ok(Some(Feed {
                    etag: response.header("etag").map(str::to_string),
                    body: response.body,
                }));
            }
            304 => return Ok(None),
            301 | 302 | 303 | 307 | 308 => {
                let to = response.header("location").and_then(|to| url.join(to).ok());
                url = to.ok_or(Failure::NoCalendars)?;
            }
            _ => return Err(failure(&response)),
        }
    }
    Err(Failure::NoCalendars)
}

/// The https address a calendar's link stands for.
pub fn feed_address(link: &str) -> Option<Url> {
    let link = link.trim();
    let full = match link.split_once("://") {
        Some((scheme, rest)) if scheme.to_ascii_lowercase().starts_with("webcal") => {
            format!("https://{rest}")
        }
        Some(_) => link.to_string(),
        None => format!("https://{link}"),
    };
    Url::parse(&full)
        .ok()
        .filter(|u| safe(u) && u.host_str().is_some_and(|h| h.contains('.') || loopback(u)))
}

/// Only HTTPS; without it only on this computer.
fn safe(url: &Url) -> bool {
    url.scheme() == "https" || (url.scheme() == "http" && loopback(url))
}

fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => name == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Whether `other` is a server of the site `host` is on: iCloud's calendars are on
/// `p42-caldav.icloud.com`, for a sign-in at `caldav.icloud.com`.
fn related(host: &str, other: &str) -> bool {
    let (host, other) = (host.to_ascii_lowercase(), other.to_ascii_lowercase());
    let under = |name: &str, site: &str| {
        name == site
            || name
                .strip_suffix(site)
                .is_some_and(|rest| rest.ends_with('.'))
    };
    if under(&other, &host) {
        return true;
    }
    if host.parse::<std::net::IpAddr>().is_ok() || other.parse::<std::net::IpAddr>().is_ok() {
        return false;
    }
    let Some((_, site)) = host.split_once('.') else {
        return false;
    };
    // Not where anyone can have a name: "com", "co.uk".
    let labels: Vec<&str> = site.split('.').collect();
    let open = labels.len() < 2 || (labels.len() == 2 && labels.iter().all(|l| l.len() <= 3));
    under(&host, &other) && other.contains('.') && !open || (!open && under(&other, site))
}

/// A file's address as the server's own path, whichever way it was written.
fn href(at: &Url, href: &str) -> Option<String> {
    at.join(href.trim()).ok().map(|u| u.path().to_string())
}

fn failure(response: &Response) -> Failure {
    match response.status {
        401 => Failure::SignIn,
        404 | 410 => Failure::Gone,
        412 => Failure::Changed,
        408 | 423 | 425 | 429 | 500..=599 if response.status != 501 && response.status != 507 => {
            Failure::Later(response.status)
        }
        200..=399 | 405 => Failure::NoCalendars,
        status => Failure::Refused(status, said(&response.body)),
    }
}

/// What the server says of a refusal, in a few words, if it says anything readable.
fn said(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(&body[..body.len().min(4096)]);
    let words = match roxmltree::Document::parse(&text) {
        Ok(doc) => {
            let found = doc.descendants().find(|n| {
                matches!(
                    n.tag_name().name(),
                    "responsedescription" | "message" | "error-description"
                )
            });
            found.and_then(|n| n.text()).unwrap_or_default().to_string()
        }
        Err(_) if text.trim_start().starts_with('<') => String::new(),
        Err(_) => text.lines().next().unwrap_or_default().to_string(),
    };
    words.trim().chars().take(200).collect()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One `response` of a multistatus, with the properties found.
#[derive(Debug, Default)]
struct Answered {
    href: String,
    status: Option<u16>,
    gone: bool,
    etag: Option<String>,
    ics: Option<String>,
    is_collection: bool,
    is_calendar: bool,
    /// Whether it may hold events.
    events: bool,
    name: Option<String>,
    color: Option<u32>,
    order: Option<i32>,
    writable: bool,
    ctag: Option<String>,
    sync_token: Option<String>,
    principal: Option<String>,
    home: Option<String>,
    emails: Vec<String>,
}

fn is(node: &Node, ns: &str, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name && node.tag_name().namespace() == Some(ns)
}

fn child<'a>(node: Node<'a, 'a>, ns: &str, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|n| is(n, ns, name))
}

fn words(node: Node) -> Option<String> {
    let text: String = node
        .descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect();
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// "HTTP/1.1 404 Not Found".
fn status_of(node: Node) -> Option<u16> {
    words(child(node, DAV, "status")?)?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// A multistatus: its responses, and the sync token it ends with.
fn multistatus(body: &[u8]) -> Result<(Vec<Answered>, Option<String>), Failure> {
    let text = String::from_utf8_lossy(body);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let doc = roxmltree::Document::parse(text).map_err(|_| Failure::NoCalendars)?;
    let root = doc.root_element();
    if !is(&root, DAV, "multistatus") {
        return Err(Failure::NoCalendars);
    }
    let mut answers = Vec::new();
    for response in root.children().filter(|n| is(n, DAV, "response")) {
        let Some(href) = child(response, DAV, "href").and_then(words) else {
            continue;
        };
        let status = status_of(response);
        let mut answer = Answered {
            href,
            status,
            gone: matches!(status, Some(404 | 410)),
            events: true,
            writable: true,
            ..Answered::default()
        };
        for stat in response.children().filter(|n| is(n, DAV, "propstat")) {
            if status_of(stat).is_some_and(|s| !(200..300).contains(&s)) {
                continue;
            }
            if let Some(props) = child(stat, DAV, "prop") {
                read_props(props, &mut answer);
            }
        }
        answers.push(answer);
    }
    let token = child(root, DAV, "sync-token").and_then(words);
    Ok((answers, token))
}

fn read_props(props: Node, answer: &mut Answered) {
    let inner = |node: Node| {
        node.descendants()
            .find(|n| is(n, DAV, "href"))
            .and_then(words)
    };
    for prop in props.children().filter(Node::is_element) {
        let name = prop.tag_name().name();
        match (prop.tag_name().namespace().unwrap_or_default(), name) {
            (DAV, "getetag") => answer.etag = words(prop),
            (CAL, "calendar-data") => answer.ics = words(prop),
            (DAV, "resourcetype") => {
                answer.is_collection = child(prop, DAV, "collection").is_some();
                answer.is_calendar = child(prop, CAL, "calendar").is_some();
            }
            (DAV, "displayname") => answer.name = words(prop),
            (APPLE, "calendar-color") => {
                answer.color = words(prop).and_then(|c| color(&c));
            }
            (APPLE, "calendar-order") => {
                answer.order = words(prop).and_then(|o| o.parse().ok());
            }
            (CAL, "supported-calendar-component-set") => {
                let mut kinds = prop
                    .children()
                    .filter(|n| is(n, CAL, "comp"))
                    .filter_map(|n| n.attribute("name"))
                    .peekable();
                answer.events =
                    kinds.peek().is_none() || kinds.any(|k| k.eq_ignore_ascii_case("VEVENT"));
            }
            (DAV, "current-user-privilege-set") => {
                answer.writable = prop.descendants().any(|n| {
                    ["all", "write", "write-content", "bind"]
                        .iter()
                        .any(|p| is(&n, DAV, p))
                });
            }
            (SERVER, "getctag") => answer.ctag = words(prop),
            (DAV, "sync-token") => answer.sync_token = words(prop),
            (DAV, "current-user-principal") => answer.principal = inner(prop),
            (DAV, "principal-URL") if answer.principal.is_none() => {
                answer.principal = inner(prop);
            }
            (CAL, "calendar-home-set") => answer.home = inner(prop),
            (CAL, "calendar-user-address-set") => {
                answer.emails = prop
                    .descendants()
                    .filter(|n| is(n, DAV, "href"))
                    .filter_map(words)
                    .filter_map(|h| {
                        let scheme = h.get(..7)?;
                        scheme
                            .eq_ignore_ascii_case("mailto:")
                            .then(|| h[7..].to_string())
                    })
                    .collect();
            }
            _ => {}
        }
    }
}

/// "#RRGGBB", "#RRGGBBAA" or a colour's name.
pub(crate) fn color(value: &str) -> Option<u32> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        return match hex.len() {
            6 | 8 => u32::from_str_radix(hex.get(..6)?, 16).ok(),
            3 => {
                let short = u32::from_str_radix(hex, 16).ok()?;
                let (r, g, b) = (short >> 8, (short >> 4) & 15, short & 15);
                Some(((r * 17) << 16) | ((g * 17) << 8) | (b * 17))
            }
            _ => None,
        };
    }
    let names: HashMap<&str, u32> = [
        ("red", 0xff3b30),
        ("orange", 0xff9500),
        ("yellow", 0xffcc00),
        ("green", 0x34c759),
        ("blue", 0x007aff),
        ("purple", 0xaf52de),
        ("brown", 0xa2845e),
    ]
    .into();
    names.get(value.to_ascii_lowercase().as_str()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, HOME, WORK, Ways};

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    fn sign_in(password: &str) -> Auth {
        Auth::Password {
            user: "ann".into(),
            password: password.into(),
        }
    }

    fn dav(fake: &Arc<Fake>) -> Dav {
        Dav::new(
            fake.clone(),
            sign_in("secret"),
            &url("https://cal.example.com"),
        )
    }

    fn ics(uid: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:R&D <1>\r\nDTSTART:20261203T120000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    #[test]
    fn an_account_s_calendars_are_found_from_its_server_s_name() {
        let fake = Arc::new(Fake::new(Ways::default()));
        let dav = dav(&fake);
        let first = &addresses("cal.example.com", &[])[0];
        let place = dav.place(first).unwrap();
        assert_eq!(place.home, format!("https://cal.example.com{HOME}"));
        assert_eq!(place.emails, ["ann@example.com"]);
        assert!(place.invites);
        let all = dav.calendars(&url(&place.home)).unwrap();
        // Neither the task list nor the inbox for invitations.
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].name, "Work & play");
        assert_eq!(all[0].color, Some(0xff9500));
        assert_eq!(all[0].order, Some(2));
        assert!(all[0].writable && !all[1].writable);
        assert_eq!(all[1].name, "shared");
    }

    #[test]
    fn one_calendar_s_address_is_that_calendar_or_leads_to_all_of_them() {
        let fake = Arc::new(Fake::new(Ways::default()));
        let dav = dav(&fake);
        let work = url(&format!("https://cal.example.com{WORK}"));
        let one = dav.place(&work).unwrap();
        assert_eq!(one.home, work.as_str());
        assert_eq!(dav.calendars(&work).unwrap().len(), 1);
        let all = dav.whole_place(&work).unwrap();
        assert_eq!(all.home, format!("https://cal.example.com{HOME}"));
        assert_eq!(all.emails, ["ann@example.com"]);
        assert_eq!(dav.calendars(&url(&all.home)).unwrap().len(), 2);
    }

    #[test]
    fn a_wrong_password_is_said_to_be_one() {
        let fake = Arc::new(Fake::new(Ways::default()));
        let wrong = Dav::new(
            fake.clone(),
            sign_in("guess"),
            &url("https://cal.example.com"),
        );
        let at = url("https://cal.example.com/dav/");
        assert_eq!(wrong.place(&at), Err(Failure::SignIn));
        fake.state.lock().unwrap().offline = true;
        assert!(matches!(wrong.place(&at), Err(Failure::Offline(_))));
    }

    #[test]
    fn only_what_changed_is_brought() {
        for tokens in [true, false] {
            let fake = Arc::new(Fake::new(Ways {
                tokens,
                page: 2,
                ..Ways::default()
            }));
            let dav = dav(&fake);
            for n in 0..5 {
                fake.write(&format!("{WORK}{n}.ics"), &ics(&n.to_string()));
            }
            let listed = || {
                dav.calendars(&url("https://cal.example.com/dav/ann/"))
                    .unwrap()
                    .remove(0)
            };
            let mut etags = BTreeMap::new();
            let mut token = None;
            let mut sync = |expect: (usize, usize)| {
                let delta = dav.changes(&listed(), token.as_deref(), &etags).unwrap();
                assert_eq!(
                    (delta.changed.len(), delta.removed.len()),
                    expect,
                    "tokens: {tokens}"
                );
                for file in &delta.changed {
                    assert!(file.ics.contains("R&D <1>"));
                    etags.insert(file.href.clone(), file.etag.clone());
                }
                for gone in &delta.removed {
                    etags.remove(gone);
                }
                token = delta.token.clone();
            };
            sync((5, 0));
            sync((0, 0));
            for n in 0..4 {
                fake.write(&format!("{WORK}{n}.ics"), &ics("new"));
            }
            fake.remove(&format!("{WORK}4.ics"));
            sync((4, 1));
            // The server lost track of what it told before.
            let version = fake.state.lock().unwrap().version;
            fake.state.lock().unwrap().forgot = version + 1;
            fake.write(&format!("{WORK}5.ics"), &ics("5"));
            fake.remove(&format!("{WORK}0.ics"));
            sync((1, 1));
        }
    }

    #[test]
    fn a_file_is_never_written_over_a_newer_one() {
        let fake = Arc::new(Fake::new(Ways::default()));
        let dav = dav(&fake);
        let at = url(&format!("https://cal.example.com{WORK}a.ics"));
        let first = dav.put(&at, &ics("a"), None).unwrap();
        assert_eq!(dav.put(&at, &ics("a"), None), Err(Failure::Changed));
        let second = dav.put(&at, &ics("a"), Some(&first)).unwrap();
        assert_eq!(dav.put(&at, &ics("a"), Some(&first)), Err(Failure::Changed));
        assert_eq!(dav.file(&at).unwrap().etag, second);
        assert_eq!(dav.delete(&at, first.as_deref()), Err(Failure::Changed));
        dav.delete(&at, second.as_deref()).unwrap();
        // Gone already is as good.
        dav.delete(&at, None).unwrap();
        assert_eq!(dav.file(&at), Err(Failure::Gone));
    }

    /// Answers anything with a redirect.
    struct Away(&'static str, std::sync::Mutex<Vec<Request>>);

    impl Transport for Away {
        fn send(&self, request: &Request) -> Result<Response, String> {
            self.1.lock().unwrap().push(request.clone());
            Ok(Response {
                status: 302,
                headers: vec![("location".into(), self.0.into())],
                body: Vec::new(),
            })
        }
    }

    #[test]
    fn the_password_goes_to_no_other_site() {
        for (to, asked) in [
            ("https://evil.example.org/dav/", 1),
            ("http://cal.example.com/dav/", 1),
            ("https://dav.example.com/", 6),
        ] {
            let away = Arc::new(Away(to, Default::default()));
            let dav = Dav::new(
                away.clone(),
                sign_in("secret"),
                &url("https://cal.example.com"),
            );
            let failure = dav.calendars(&url("https://cal.example.com/")).unwrap_err();
            assert_eq!(away.1.lock().unwrap().len(), asked, "{to}");
            if asked == 1 {
                assert_eq!(failure, Failure::Elsewhere(to.into()));
            }
        }
        // A website without calendars is never shown it.
        struct Site(std::sync::Mutex<Vec<Request>>);
        impl Transport for Site {
            fn send(&self, request: &Request) -> Result<Response, String> {
                self.0.lock().unwrap().push(request.clone());
                Ok(Response {
                    status: 405,
                    ..Response::default()
                })
            }
        }
        let site = Arc::new(Site(Default::default()));
        let transport: Arc<dyn Transport> = site.clone();
        let found = find(
            &transport,
            &sign_in("secret"),
            &[url("https://example.com/")],
        );
        assert_eq!(found, Err(Failure::NoCalendars));
        let asked = site.0.lock().unwrap();
        assert!(!asked.is_empty());
        assert!(
            asked
                .iter()
                .flat_map(|r| &r.headers)
                .all(|(k, _)| *k != "Authorization")
        );
        assert!(related("caldav.icloud.com", "p42-caldav.icloud.com"));
        assert!(related("example.com", "cal.example.com"));
        assert!(related("cal.example.com", "example.com"));
        assert!(!related("example.com", "other.com"));
        assert!(!related("example.co.uk", "evil.co.uk"));
        assert!(!related("example.com", "badexample.com"));
        assert!(!related("10.0.0.1", "11.0.0.1"));
    }

    #[test]
    fn addresses_are_tried_likeliest_first() {
        let at = |typed: &str, hosts: &[&str]| -> Vec<String> {
            let hosts: Vec<String> = hosts.iter().map(|h| h.to_string()).collect();
            addresses(typed, &hosts)
                .iter()
                .map(Url::to_string)
                .collect()
        };
        assert_eq!(
            at("ann@example.com", &["mail.example.com"]),
            [
                "https://mail.example.com/.well-known/caldav",
                "https://example.com/.well-known/caldav"
            ]
        );
        assert_eq!(at("ann@icloud.com", &[])[0], "https://caldav.icloud.com/");
        // Google's by its address there, also for a domain whose mail it runs.
        let google = |user: &str| format!("https://www.google.com/calendar/dav/{user}/user");
        assert_eq!(at("ann@gmail.com", &[])[0], google("ann@gmail.com"));
        // Its app password goes nowhere else.
        let work = at("ann@example.com", &["imap.gmail.com", "smtp.gmail.com"]);
        assert_eq!(work, [google("ann@example.com")]);
        assert!(!at("ann@notgmail.com", &[])[0].contains("google"));
        assert_eq!(
            at("cloud.example.com/remote.php/dav", &[]),
            ["https://cloud.example.com/remote.php/dav"]
        );
        assert_eq!(at("http://example.com/dav", &[]), Vec::<String>::new());
        assert_eq!(
            feed_address("webcal://example.com/a.ics").unwrap().as_str(),
            "https://example.com/a.ics"
        );
        assert_eq!(feed_address("just words"), None);
    }

    #[test]
    fn colours_are_read_however_they_are_written() {
        assert_eq!(color("#FF9500FF"), Some(0xff9500));
        assert_eq!(color("#f90"), Some(0xff9900));
        assert_eq!(color("blue"), Some(0x007aff));
        assert_eq!(color("#日本"), None);
    }
}
