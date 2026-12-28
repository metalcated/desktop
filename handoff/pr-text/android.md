<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

A phone set up from a computer's code did not get the accounts added on the computer later, and a second scan replaced the phone's preferences.

## Change

- After a scan the phone stays paired with the computer. While Nimbra is open on the same network it asks once a minute whether the computer has something for it, and says what was added.
- A second scan lists only what is new and leaves the phone's settings and accounts alone. With nothing new it only pairs.
- **Settings › Paired computers** lists them, with Check now and Remove. The accounts that came stay when a computer is removed.
- The engine is 0.1.132004.

## Verification

- The whole unit test suite: 1,112 passed, none failed. After the last change (the phone waits two seconds before it confirms) its scan tests passed again.
- With the real engine against the desktop app's own dialog, in another process: a first scan, an account added later that arrived with its password, a second scan, and removing the pairing on both sides.
- Every new screen looked at, in light and dark.
- Not tried yet: a real phone with a real computer.

![A second scan, the pairing, the paired computers and Settings](https://raw.githubusercontent.com/metalcated/desktop/52eeae3f41de1add0478cf2699c6c6d6cb994945/handoff/pr/android-paired.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
