<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYHrwWkRdACrkG8yhN755Yr6)_

## Problem

A new folder could not be made inside Inbox: nothing offered it, and folders that were there already stood apart from it.

Renaming a folder "Orders" to "Orders/Shipped" ended in an error that did not say why: mail servers use "/" to put one folder inside another.

## Change

- **New folder inside…** when Inbox is touched and held, in Mailboxes and in the sidebar, with Inbox chosen already. Not for Gmail, whose labels are beside the inbox, or a server that keeps no folders there; the engine says which.
- Folders inside Inbox are listed under it, by their own names. Inbox is also a choice under Nest under.
- **A "/" in a name is explained as it is typed.** Where the folder would go inside itself the save button is off. A slash that looks the same and does not nest is offered, and used only when picked.
- The new words are in all 25 languages.
- The engine is 0.1.132006.

## Verification

- `testDebugUnitTest` against the released engine: 1,135 passed, 0 failed. `assembleDebug` builds.
- The same steps on drawn screens (Robolectric) with sample mail: phone in light and dark, and the tablet's sidebar.

- Not tried yet: a real mail server, VoiceOver or TalkBack.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhgPCPQYoXLvoM68Kf
