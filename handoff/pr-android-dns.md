<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

The lookups behind senders' pictures always asked Cloudflare over an encrypted connection, and Android had no setting for it at all. The Mac has a switch, a list of servers and a server of one's own (metalcated/desktop PR 18).

## Change

- Settings > Privacy & Security > Profile Pictures has Encrypted DNS, on as before, and the DNS server: Cloudflare, Google, Quad9, AdGuard, Control D, DNS4EU, OpenDNS, or Custom with an https:// or tls:// address.
- A pick is asked once whether it answers, and the page says so. While it does not, no new picture loads: Nimbra never goes back to unencrypted lookups by itself.
- Custom with no address saved yet leaves the server before in use, and the page says which. An address that isn't encrypted is refused with the reason.
- The choice is in the engine's settings, so a settings backup carries it between devices.
- "Encrypted DNS" and what it does are in the app's 25 languages. The server list's own words are in English only, as on the Mac.
- It covers senders' pictures only, as on the Mac. Mail and calendar servers are still found through the system's DNS.

This is the same as the pull request for metalcated/ios.

## Verification (screenshots and videos)

- All 1,091 unit tests pass, 7 of them new for this page.
- The page was drawn and looked at in light, dark, German and at a large font size, without an emulator. TODO-EMULATOR
- Each public server answered from the Mac with the same engine. Not tried on a real phone or tablet.

![As it opens, Custom picked, an address refused, a server that gave no answer](https://raw.githubusercontent.com/metalcated/desktop/b990ebb73de236d559ca61b7e4f5c52dbc0b0f4a/handoff/shots/android-dns/light.png)
![Dark with an answer, the list, German at a large font size](https://raw.githubusercontent.com/metalcated/desktop/b990ebb73de236d559ca61b7e4f5c52dbc0b0f4a/handoff/shots/android-dns/dark-menu-german.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
