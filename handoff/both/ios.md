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
- **Fix:** the app hung with the calendar open and the keyboard up: on an iPhone in Month view as soon as a sheet over it had the keyboard (a new event, any page for adding a calendar), and on an iPad on its side when the keyboard was hidden while searching. The room under the calendar's lists is now read without the keyboard. Both were in main before.
- **Filters that say exactly which mail:** contains, is, starts, ends, at a domain or a pattern, in all or any of the lines, with exceptions.
- **Filter messages like this** in a message's touch-and-hold menu, which is in sections now, with Report spam and Move to trash last.
- The engine is 0.1.132005.

## Verification

- On a Mac, the whole suite of the merged branch: TESTS
- The freezes, on an iPhone 17 Pro and an iPad mini simulator: gone with a new event, the Google page and the search.
- Not tried yet: a real Google account on an iPhone, the freeze on a real device.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
