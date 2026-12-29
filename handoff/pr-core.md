<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEQP1K2T7szaLK9s1dad149)_

## Problem

Inbox categories were set one account at a time, a few messages were in neither Important nor Other, and many newsletters were not recognized.

## Change

- One setting (`Settings::focused_inbox`, `Engine::focused_inbox` and `set_focused_inbox` in Swift and Kotlin) divides every account's inbox into Focused and Other, one added later too. An account can still be set apart. It is in the settings backup and the phone setup.
- Focused holds all of the inbox that is not in Other, so nothing is in neither.
- Mail with an unsubscribe link and a marketing service's mark, and mail from an address named for it (`newsletter@`, `offers@`), is a newsletter. Kept mail is sorted again once.
- A sender's chosen category always holds, unless someone else wrote in the conversation.

## Verification

In the cloud on Linux: the whole suite, 2,095 passed, none failed; clippy and fmt clean. Tried through the desktop app on a local mail server with two accounts, over mail kept by the version before it too. Not tried: Gmail and JMAP accounts on a real server.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4biWwi3mCcL9FiYkBaS
