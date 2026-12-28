<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

On a phone, a Google account with its own domain could not be added for its calendars, and the calendars of a Gmail account did not come with its mail as on the desktop.

## Change

- `add_calendar_account` with `google.com` as the server opens the calendars of any Google address with an app password.
- A Google account that just took an app password brings its calendars, once. One from before is offered them. They leave with the account.
- The app password is sent to Google's server only.

The Swift and Kotlin APIs do not change.

## Verification

- nimbra-ffi 210 passed, none failed, three of them new. Clippy and fmt clean.
- With this engine the Android app's model asked Google's real server for made-up addresses, and was refused as it should be.
- Not tried yet: a real Google account on a phone.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
