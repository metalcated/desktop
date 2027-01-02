<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

The desktop app has a calendar since metalcated/desktop#6, #7 and #8. The phone apps share only this engine with it, and the engine had no calendar functions.

## Change

- `nimbra-ffi` gets the calendar for iOS and Android, on the desktop's own `nimbra-calendar` crate, taken from `metalcated/desktop` at `1da95d7e`. So an event, a repeating rule or an invitation is read and written the same way everywhere.
- It covers CalDAV accounts, a mail account's own calendars, Microsoft 365, Google, calendars by link and calendars kept on the device; making, changing, moving and deleting events, with "only this one", "this and following" and "all"; answering invitations; reminders; search; and changes made offline, sent later.
- `nimbra-core` gets what that needs: a sign-in for calendars apart from the mail's, a calendar server's requests, and its password kept under a name the keychain takes.
- The Kotlin and Swift bindings are regenerated. Nothing that was in them is gone.

## Verification

- Locally on Linux: `nimbra-core` 1,827 tests pass and `nimbra-ffi` 196 pass, clippy and fmt are clean.
- Built for Android (arm64 and x86_64) and iOS (device and simulator).
- Not tried yet with a real iCloud, Fastmail, Microsoft or Google account.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
