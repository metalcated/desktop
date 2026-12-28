<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

On a phone, a Google account with its own domain could not be added for its calendars, and the calendars of a Gmail account did not come with its mail as on the desktop.

Nor could a filter say what a search can't: a pattern, any of several conditions, an exception.

## Change

- `add_calendar_account` with `google.com` as the server opens the calendars of any Google address with an app password.
- A Google account that just took an app password brings its calendars, once. One from before is offered them. They leave with the account.
- The app password is sent to Google's server only.
- **Filters with rules.** `filters::Filter::rule` holds conditions on the sender, To, Cc, subject, text and files (contains, is, at a domain, starts, ends, a regular expression), all or any of them, with exceptions. Patterns run in time linear in the text.
- `filters::Sample` offers conditions from a message; `filters::matching` finds the mail a filter matches now. New in the Swift and Kotlin APIs: `filter_matches`, `suggest_conditions`, `filter_matches_message`, `filter_rule`, `rule_hows`.

## Verification

- On a Mac, the whole suite of the merged branch: TESTS
- With this engine the Android app's model asked Google's real server for made-up addresses, and was refused as it should be.
- Not tried yet: a real Google account on a phone.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
