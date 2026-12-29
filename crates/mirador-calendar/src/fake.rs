//! A CalDAV server in memory, for tests: what RFC 4791, 6578 and 6638 ask of one, and a few
//! of the ways real ones differ (`Ways`).

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::dav::{Request, Response, Transport};

#[derive(Clone, Copy, Debug)]
pub struct Ways {
    /// It has sync tokens (RFC 6578).
    pub tokens: bool,
    /// It says the version of a file it was sent.
    pub etags_on_put: bool,
    /// The most changes it lists at once.
    pub page: usize,
}

impl Default for Ways {
    fn default() -> Self {
        Ways {
            tokens: true,
            etags_on_put: true,
            page: 1000,
        }
    }
}

#[derive(Default)]
pub struct State {
    /// By path: version and file.
    pub files: BTreeMap<String, (u64, String)>,
    /// Each change: its number and the path.
    log: Vec<(u64, String)>,
    pub version: u64,
    /// Every request, as "METHOD path".
    pub asked: Vec<String>,
    pub offline: bool,
    pub user: String,
    /// A file anyone who knows its address can read.
    pub open: Option<String>,
    pub password: String,
    /// An access token it takes too, as Google does.
    pub token: Option<String>,
    /// Tokens before this one are no longer known.
    pub forgot: u64,
    /// The status any write is refused with.
    pub refuse: Option<u16>,
}

pub struct Fake {
    pub ways: Ways,
    pub state: Mutex<State>,
}

pub const HOME: &str = "/dav/ann/";
pub const WORK: &str = "/dav/ann/work/";

impl Fake {
    pub fn new(ways: Ways) -> Self {
        Fake {
            ways,
            state: Mutex::new(State {
                user: "ann".into(),
                password: "secret".into(),
                version: 1,
                ..State::default()
            }),
        }
    }

    /// Someone else writes a file.
    pub fn write(&self, path: &str, ics: &str) {
        self.state.lock().unwrap().write(path, ics);
    }

    pub fn remove(&self, path: &str) {
        self.state.lock().unwrap().remove(path);
    }

    pub fn read(&self, path: &str) -> Option<String> {
        self.state
            .lock()
            .unwrap()
            .files
            .get(path)
            .map(|f| f.1.clone())
    }

    pub fn paths(&self) -> Vec<String> {
        self.state.lock().unwrap().files.keys().cloned().collect()
    }

    /// What was asked since the last time.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.state.lock().unwrap().asked)
    }
}

impl State {
    fn write(&mut self, path: &str, ics: &str) {
        self.version += 1;
        self.files
            .insert(path.to_string(), (self.version, ics.to_string()));
        self.log.push((self.version, path.to_string()));
    }

    fn remove(&mut self, path: &str) {
        self.version += 1;
        self.files.remove(path);
        self.log.push((self.version, path.to_string()));
    }
}

fn answer(status: u16, body: impl Into<String>) -> Response {
    Response {
        status,
        headers: vec![(
            "dav".into(),
            "1, access-control, calendar-access, calendar-auto-schedule".into(),
        )],
        body: body.into().into_bytes(),
    }
}

fn many(inner: &str) -> Response {
    answer(
        207,
        format!(
            "<?xml version=\"1.0\"?><D:multistatus xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\" \
xmlns:CS=\"http://calendarserver.org/ns/\" xmlns:I=\"http://apple.com/ns/ical/\">{inner}</D:multistatus>"
        ),
    )
}

fn found(href: &str, props: &str) -> String {
    format!(
        "<D:response><D:href>{href}</D:href><D:propstat><D:prop>{props}</D:prop>\
<D:status>HTTP/1.1 200 OK</D:status></D:propstat><D:propstat><D:prop><I:nope/></D:prop>\
<D:status>HTTP/1.1 404 Not Found</D:status></D:propstat></D:response>"
    )
}

fn status(href: &str, status: &str) -> String {
    format!(
        "<D:response><D:href>{href}</D:href><D:status>HTTP/1.1 {status}</D:status></D:response>"
    )
}

impl Transport for Fake {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let mut state = self.state.lock().unwrap();
        if state.offline {
            return Err("offline".into());
        }
        let url = url::Url::parse(&request.url).unwrap();
        let path = url.path().to_string();
        state.asked.push(format!("{} {path}", request.method));
        if path == "/.well-known/caldav" {
            let mut to = answer(301, "");
            to.headers.push(("location".into(), "/dav/".into()));
            return Ok(to);
        }
        let header = |name: &str| {
            let found = request.headers.iter().find(|(k, _)| *k == name);
            found.map(|(_, v)| v.clone())
        };
        let expected = format!(
            "Basic {}",
            base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                format!("{}:{}", state.user, state.password)
            )
        );
        let bearer = state.token.as_ref().map(|t| format!("Bearer {t}"));
        let signed_in = header("Authorization");
        let anyone = state.open.as_ref() == Some(&path);
        let known = signed_in.as_ref() == Some(&expected) || signed_in == bearer;
        if !anyone && (signed_in.is_none() || !known) {
            return Ok(answer(401, "Unauthorized"));
        }
        let body = request.body.clone().unwrap_or_default();
        let etag = |v: u64| format!("\"v{v}\"");
        Ok(match request.method {
            "OPTIONS" => answer(200, ""),
            // Google's two: for a sign-in on its page, and for an app password.
            "PROPFIND"
                if path == "/caldav/v2/ann@example.com/user"
                    || path == format!("/calendar/dav/{}/user", state.user) =>
            {
                many(&found(
                    &path,
                    "<D:resourcetype><D:collection/><D:principal/></D:resourcetype>\
<C:calendar-home-set><D:href>/dav/ann/</D:href></C:calendar-home-set>",
                ))
            }
            "PROPFIND" if path == "/dav/" => many(&found(
                "/dav/",
                "<D:resourcetype><D:collection/></D:resourcetype><D:current-user-principal>\
<D:href>/dav/principals/ann/</D:href></D:current-user-principal>",
            )),
            "PROPFIND" if path == "/dav/principals/ann/" => many(&found(
                &path,
                "<C:calendar-home-set><D:href>/dav/ann/</D:href></C:calendar-home-set>\
<C:calendar-user-address-set><D:href>mailto:ann@example.com</D:href><D:href>/dav/principals/ann/</D:href>\
</C:calendar-user-address-set>",
            )),
            "PROPFIND" if path == WORK => many(&found(
                WORK,
                "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>\
<D:displayname>Work &amp; play</D:displayname><D:current-user-principal>\
<D:href>/dav/principals/ann/</D:href></D:current-user-principal>",
            )),
            "PROPFIND" if path == HOME => {
                let token = if self.ways.tokens {
                    format!("<D:sync-token>token-{}</D:sync-token>", state.version)
                } else {
                    String::new()
                };
                many(
                    &[
                        found(HOME, "<D:resourcetype><D:collection/></D:resourcetype>"),
                        found(
                            WORK,
                            &format!(
                                "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>\
<D:displayname>Work &amp; play</D:displayname><I:calendar-color>#FF9500FF</I:calendar-color>\
<I:calendar-order>2</I:calendar-order><CS:getctag>c{}</CS:getctag>{token}",
                                state.version
                            ),
                        ),
                        found(
                            "/dav/ann/shared/",
                            "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>\
<D:current-user-privilege-set><D:privilege><D:read/></D:privilege></D:current-user-privilege-set>",
                        ),
                        found(
                            "/dav/ann/tasks/",
                            "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>\
<C:supported-calendar-component-set><C:comp name=\"VTODO\"/></C:supported-calendar-component-set>",
                        ),
                        found(
                            "/dav/ann/inbox/",
                            "<D:resourcetype><D:collection/><C:schedule-inbox/></D:resourcetype>",
                        ),
                    ]
                    .concat(),
                )
            }
            "REPORT" if body.contains("sync-collection") => {
                let from = body
                    .split_once("<d:sync-token>")
                    .and_then(|(_, r)| r.split_once('<'))
                    .and_then(|(t, _)| t.strip_prefix("token-")?.parse::<u64>().ok());
                let Some(from) = from.filter(|f| self.ways.tokens && *f >= state.forgot) else {
                    return Ok(answer(
                        403,
                        "<D:error xmlns:D=\"DAV:\"><D:valid-sync-token/></D:error>",
                    ));
                };
                let mut lines = String::new();
                let mut upto = from;
                let news: Vec<_> = state
                    .log
                    .iter()
                    .filter(|(v, p)| *v > from && p.starts_with(&path))
                    .collect();
                for (version, file) in news.iter().take(self.ways.page) {
                    upto = *version;
                    lines.push_str(&match state.files.get(file) {
                        Some((v, _)) => {
                            found(file, &format!("<D:getetag>{}</D:getetag>", etag(*v)))
                        }
                        None => status(file, "404 Not Found"),
                    });
                }
                if news.len() > self.ways.page {
                    lines.push_str(&status(&path, "507 Insufficient Storage"));
                } else {
                    upto = state.version;
                }
                many(&format!("{lines}<D:sync-token>token-{upto}</D:sync-token>"))
            }
            "REPORT" if body.contains("calendar-query") => many(
                &state
                    .files
                    .iter()
                    .filter(|(p, _)| p.starts_with(&path))
                    .map(|(p, (v, _))| found(p, &format!("<D:getetag>{}</D:getetag>", etag(*v))))
                    .collect::<String>(),
            ),
            "REPORT" => many(
                &body
                    .split("<d:href>")
                    .skip(1)
                    .filter_map(|p| p.split_once('<').map(|(p, _)| p))
                    .map(|p| match state.files.get(p) {
                        Some((v, ics)) => found(
                            p,
                            &format!(
                                "<D:getetag>{}</D:getetag><C:calendar-data>{}</C:calendar-data>",
                                etag(*v),
                                ics.replace('&', "&amp;").replace('<', "&lt;")
                            ),
                        ),
                        None => status(p, "404 Not Found"),
                    })
                    .collect::<String>(),
            ),
            "GET" => match state.files.get(&path) {
                Some((v, ics)) => {
                    let mut file = answer(200, ics.clone());
                    file.headers.push(("etag".into(), etag(*v)));
                    file
                }
                None => answer(404, ""),
            },
            "PUT" | "DELETE" => {
                if let Some(status) = state.refuse {
                    return Ok(answer(status, "Not in this calendar"));
                }
                let now = state.files.get(&path).map(|(v, _)| etag(*v));
                let taken = header("If-None-Match").is_some() && now.is_some();
                let stale = header("If-Match").is_some_and(|e| now.as_ref() != Some(&e));
                if taken || stale {
                    return Ok(answer(412, ""));
                }
                if request.method == "DELETE" {
                    if now.is_none() {
                        return Ok(answer(404, ""));
                    }
                    state.remove(&path);
                    return Ok(answer(204, ""));
                }
                state.write(&path, &body);
                let mut done = answer(201, "");
                if self.ways.etags_on_put {
                    let version = state.version;
                    done.headers.push(("etag".into(), etag(version)));
                }
                done
            }
            _ => answer(405, ""),
        })
    }
}
