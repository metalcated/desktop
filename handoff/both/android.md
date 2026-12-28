<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

Add a calendar turned Google away on phones: it said a password does not work. With an app password it does, as on the desktop.

Filters could only say what a search can, and making one meant opening the message first.

## Change

- **Google Calendar** is always in Add a calendar. Without a Google client in the build it takes the address and an app password, with Google's page for making one a tap away, and the secret link as the other way.
- A Gmail account added or signed in with an app password brings its calendars, and one from before offers them.
- What Google refuses is said in plain words, on the page it was typed in.
- After a computer's code was scanned, a Google calendar that could not come along says how to add it.
- **Filters that say exactly which mail:** contains, is, starts, ends, at a domain or a pattern, in all or any of the lines, with exceptions.
- **Filter messages like this** in a message's touch-and-hold menu, which is in sections now, with Report spam and Move to trash last.
- The engine is 0.1.132005.

## Verification

- The whole unit test suite of the merged branch: TESTS
- With the real engine, Google's own server refused made-up addresses, and the page said so.
- Every new screen looked at, in light and dark.
- Not tried yet: a real Google account on a phone.

![Google Calendar with an app password, one that Google refused, and the calendars of a Gmail account offered](https://raw.githubusercontent.com/metalcated/desktop/85842505156fcdce3e9f9e5fe626bc7d2459e55f/handoff/pr/android-google.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
