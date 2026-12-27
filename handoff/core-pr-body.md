<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXY7Lf3thbBtAApnRszxpbau1)_

## Problem

Encrypted DNS for sender pictures could only ask Cloudflare's 1.1.1.1. Someone who trusts another resolver, or runs their own, could only turn it off.

## Change

- `private_net` asks the server the user picks: Cloudflare (still the default), Google, Quad9, AdGuard, Control D, DNS4EU or OpenDNS, or one of their own over HTTPS (RFC 8484) or TLS (RFC 7858). Quad9 and DNS4EU go over TLS, because over HTTPS they take only HTTP/2.
- `Settings` has `dns_server` and `dns_custom`, with defaults that keep today's behavior. A settings backup carries both, and one that names a server this version does not know leaves the device's own.
- `private_net::check` says whether a server answers, and if not, whether it can't be reached, has no valid certificate, or does not speak DNS.
- Swift and Kotlin: `Preferences.dnsServer` and `dnsCustom`, `dnsServers`, `dnsServerAddress` and `checkDnsServer`. Both bindings are regenerated, with nothing removed.
- **Breaking** for the crate: `private_net::Route` has `dns` in place of `secure_dns`.

A server that does not answer finds no picture. Nothing is looked up unencrypted instead. Mail and calendar servers are still found through the system's DNS, as before.

## Verification

- With main merged in (53a21193): 1,835 `nimbra-core` tests and 200 `nimbra-ffi` tests pass on Linux, and clippy and rustfmt are clean.
- On macOS, before that merge: the DNS, settings and backup tests (131) pass, and so do the three live tests. All seven providers answer, a logo's record and a download are found through each, and custom servers answer or give the right reason.
- Not tried: IPv6, and the phone apps, which have no page for this yet.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bjTnyWf3D7cbbnipKN
