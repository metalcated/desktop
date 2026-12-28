<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

Add a calendar turned Google away on phones: it said a password does not work. With an app password it does, as on the desktop.

## Change

- **Google Calendar** is always in Add a calendar. Without a Google client in the build it takes the address and an app password, with Google's page for making one a tap away, and the secret link as the other way.
- A Gmail account added or signed in with an app password brings its calendars, and one from before offers them.
- What Google refuses is said in plain words, on the page it was typed in.
- After a computer's code was scanned, a Google calendar that could not come along says how to add it.
- **Fix:** with the calendar's Month view behind a sheet, the app hung as soon as the keyboard opened (a new event, any page for adding a calendar). `CalendarView` no longer makes room for a keyboard that isn't its own search's. This was in main before.
- The engine is 0.1.132005.

## Verification

- On a Mac, the whole suite: 1,185 of 1,186 passed. The one that fails, `StarredFirstTests/offOrWithNothingStarredItIsThePlainList`, is a known failure in US Eastern time.
- The freeze, on an iPhone 17 Pro simulator: gone in all four views with a new event and with the Google page; adding an event works, and search results stay above the keyboard.
- Not tried yet: a real Google account on an iPhone, the freeze on a real device.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
