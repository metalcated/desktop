<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

The lookups behind senders' pictures always asked Cloudflare over an encrypted connection, and iPhone and iPad had no setting for it at all. The Mac has a switch, a list of servers and a server of one's own (metalcated/desktop PR 18).

## Change

- Settings > Privacy & Security > Profile Pictures has Encrypted DNS, on as before, and the DNS server: Cloudflare, Google, Quad9, AdGuard, Control D, DNS4EU, OpenDNS, or Custom with an https:// or tls:// address.
- A pick is asked once whether it answers, and the page says so. While it does not, no new picture loads: Nimbra never goes back to unencrypted lookups by itself.
- Custom with no address saved yet leaves the server before in use, and the page says which. An address that isn't encrypted is refused with the reason.
- The choice is in the engine's settings, so a settings backup carries it between devices.
- "Encrypted DNS" and what it does are in the app's 25 languages. The server list's own words are in English only, as on the Mac.
- It covers senders' pictures only, as on the Mac. Mail and calendar servers are still found through the system's DNS.

This is the same as the pull request for metalcated/android.

## Verification (screenshots and videos)

- TESTS-LINE
- Tried by hand with sample mail in the iPhone simulator: Custom left without an address, an address saved, another server and back, the switch off and on. In sample mail nothing goes to the network, so what a server answers was set for the pictures.
- Each public server answered from the Mac with the same engine. Not tried on a real iPhone or iPad.

![As it opens, the list, Custom without an address, an address refused](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-pr/dns-iphone.png)
![An answer in dark, no answer, German, iPad](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-pr/dns-answers-german-ipad.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
