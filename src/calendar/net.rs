//! The calendar engine's way to the network (`mirador_calendar::dav::Transport`), and the
//! search for an account's calendar server. Blocking: off the main thread.

use std::sync::Arc;
use std::time::Duration;

use mirador_calendar::Url;
use mirador_calendar::dav::{self, Auth, Failure, Place, Request, Response, Transport};

/// The most an answer may be: a first sync brings every event of a calendar at once.
const MOST_BYTES: u64 = 200 * 1024 * 1024;

pub struct Net(ureq::Agent);

impl Net {
    pub fn new() -> Self {
        let config = crate::http::settings()
            .max_redirects(0)
            // The engine reads what a server said with a refusal.
            .http_status_as_error(false)
            // PROPFIND, REPORT and MKCALENDAR.
            .allow_non_standard_methods(true)
            .user_agent(concat!("Mirador/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(180)))
            .build();
        Net(crate::http::agent(config))
    }
}

impl Transport for Net {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let mut out = ureq::http::Request::builder()
            .method(request.method)
            .uri(&request.url);
        for (name, value) in &request.headers {
            out = out.header(*name, value);
        }
        let answer = match &request.body {
            Some(body) => self
                .0
                .run(out.body(body.as_str()).map_err(|e| e.to_string())?),
            None => self.0.run(out.body(()).map_err(|e| e.to_string())?),
        };
        let mut answer = answer.map_err(|e| e.to_string())?;
        let headers = answer
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
            .collect();
        let body = answer
            .body_mut()
            .with_config()
            .limit(MOST_BYTES)
            .read_to_vec()
            .map_err(|e| e.to_string())?;
        Ok(Response {
            status: answer.status().as_u16(),
            headers,
            body,
        })
    }
}

/// Where to look for an account's calendars.
#[derive(Clone, Debug, Default)]
pub struct Search {
    /// What the user typed (a server's address, or their own), or the mail account's address.
    pub typed: String,
    /// The mail account's servers, which often have the calendars too.
    pub hosts: Vec<String>,
}

/// Finds the account's calendars: at the address typed, what its provider is known to use,
/// what its domain says (RFC 6764's SRV and TXT records), and the usual place on its servers.
pub fn find(
    transport: &Arc<dyn Transport>,
    search: &Search,
    auth: &Auth,
) -> Result<(Url, Place), Failure> {
    let domain = search
        .typed
        .rsplit_once('@')
        .filter(|_| !search.typed.contains('/'))
        .map(|(_, domain)| domain.trim().to_string());
    let mut usual = dav::addresses(&search.typed, &search.hosts);
    // An account at Google has only Google's: its app password goes to no other server.
    let at_google = usual
        .first()
        .and_then(Url::host_str)
        .is_some_and(dav::of_google);
    let mut addresses = Vec::new();
    if let Some(domain) = domain.filter(|d| !d.is_empty() && !at_google && !cfg!(test)) {
        let name = format!("_caldavs._tcp.{domain}");
        let path = mirador_core::dns::txt(&name)
            .unwrap_or_default()
            .iter()
            .find_map(|text| text.strip_prefix("path=").map(str::to_string))
            .filter(|path| path.starts_with('/'))
            .unwrap_or_else(|| "/.well-known/caldav".into());
        for service in mirador_core::dns::srv(&name).unwrap_or_default() {
            let url = format!("https://{}:{}{path}", service.host, service.port);
            addresses.extend(Url::parse(&url));
        }
    }
    // What the provider is known to use, or the address typed, goes first.
    let first = usual.drain(..usual.len().min(1)).collect::<Vec<_>>();
    let all: Vec<Url> = first.into_iter().chain(addresses).chain(usual).collect();
    dav::find(transport, auth, &all)
}
