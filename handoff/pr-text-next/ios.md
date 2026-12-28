<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

An iPhone or iPad set up from a computer's code did not get the accounts added on the computer later, and a second scan replaced its preferences.

## Change

- After a scan the device stays paired with the computer. While Nimbra is open on the same network it asks once a minute whether the computer has something for it, and says what was added.
- A second scan lists only what is new and leaves the device's settings and accounts alone. With nothing new it only pairs.
- **Settings › Paired computers** lists them, with Check now and Remove. The accounts that came stay when a computer is removed.
- **Google Calendar** is always in Add a calendar. Without a Google client in the build it takes the address and an app password, with Google's page for making one a tap away, and the secret link as the other way. A Gmail account added or signed in with an app password brings its calendars, and one from before offers them. Until now both were turned away.
- The engine is 0.1.132004.

## Verification

- On a Mac, the whole suite: 1,185 of 1,186 passed. The one that fails, `StarredFirstTests/offOrWithNothingStarredItIsThePlainList`, is a known failure in US Eastern time.
- On an iPhone simulator, the app with the real engine and a stand-in computer: a first scan signed an account in, an account added later arrived within a minute and was said, a second scan only paired, and removing the computer left the accounts.
- Not tried yet: a real iPhone and its camera with a real computer, and a real Google account on an iPhone.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
