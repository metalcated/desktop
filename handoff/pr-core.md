<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEQP1K2T7szaLK9s1dad149)_

## Problem

Focused and Other sorted mail one way only: nobody could say how strict it should be, or keep one kind of mail in Focused. Senders put in one of the two could not be listed or undone.

## Change

- **How strict Focused is:** Relaxed, Balanced (as before, the default) or Strict.
- **What goes to Other:** newsletters, promotions, mailing lists and receipts, each on or off. They follow the strictness until one is set. A receipt that needs its reader, such as a failed payment, stays in Focused.
- **Senders chosen** are listed, moved and removed. **Each account** has a switch under the one for all.
- A change sorts the mail kept on the device again at once, without the server: the desktop's store and the phones'.
- The phones can ask whether half of an inbox was ever listed, so an inbox just divided is not shown as empty.
- Gmail accounts keep Gmail's own categories.
- Breaking for the crate: `Provider::sort_inbox` also takes the rules.

## Verification

- In the cloud on Linux: 1,898 engine tests passed and 215 of 216 of the Swift and Kotlin layer. The one that failed was a new test with the wrong kind of account; fixed, and its group passes. Clippy and formatting are clean.
- Tried through the desktop app on a local mail server. Not tried: Gmail and JMAP accounts on a real server.
- MAC_RESULTS

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4biWwi3mCcL9FiYkBaS
