<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

On the desktop a Microsoft account brings its calendars with its mail (metalcated/desktop PR 14), and a calendar account's server, user and password can be changed (PR 10). The phone apps can do neither: the engine they share has no functions for it. The page that opens after a sign-in in the browser still has the old icon and a glow behind it.

## Change

- `Engine::begin_microsoft_sign_in_with_calendars` asks Microsoft for the mail and the calendars on one page. `bring_mail_calendars` then adds the calendars with that sign-in, each account's once, and says which accounts signed in for their mail alone, to offer Microsoft's page for them until `decline_mail_calendars`. They go when the account is removed.
- `Engine::change_calendar_account` moves a calendar account to another server, user or password, and keeps the name, color and events of the calendars that are on both. `show_whole_calendar_account` shows all the calendars of an account that was added by one calendar's address.
- The page after a sign-in is flat, with the envelope icon.
- `nimbra-calendar` is taken from `metalcated/desktop` at `35057f55`. The Kotlin and Swift bindings are regenerated.
- Breaking for code that makes or matches them: `CalendarOrigin::Microsoft`, `CalendarSource` and `CalendarProblem` have new fields and cases. `CHANGELOG.md` says which.

## Verification

- `nimbra-ffi`: 199 tests pass, with new ones for the calendars that come with the mail, those offered, and an account that is changed. fmt is clean.
- @@FULL@@
- Not tried yet with a real Microsoft or calendar account.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
