<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

A phone set up with the QR code got the accounts this computer had that day. One added here later had to be typed in there, a second scan replaced the phone's preferences, and nothing here said which phones had been set up.

## Change

- A phone that scans a code stays paired with this computer. When an account or a calendar is added here, a dialog asks which paired phones should have it too, with a switch for each. It goes there the next time Nimbra is open on the phone, on the same network. Nothing goes without a yes, and **Not now** leaves them all out.
- **Settings › Accounts › Paired phones and tablets** lists them, with how many of the accounts each has and what is on its way. **Accounts…** has a switch for everything a phone does not have, and **Remove** ends the pairing.
- Scanning a code again marks what the phone has already, sends only the rest, and leaves the phone's preferences alone.
- Nothing listens on the network while nothing waits for a phone, and no password is read before the phone is there.
- A Google app password goes to Google's server only. For a work address, the address's own website was tried too when Google refused.
- The engine's rev moves to metalcated/core's side of it.

A phone set up before this needs one more scan to be paired. The new labels are in English in every language for now.

## Verification

- On Linux 2,330 tests of the app and 79 of its calendar crate pass, and clippy adds no warnings. New tests cover the question about a new account, leaving one out, the paired devices' switches and Remove, a second scan, and a phone that comes for what waits.
- The Windows build type-checks from Linux.
- End to end on Linux: this app's own dialog, in one process, and the Android app's model with the real engine, in another: a first scan, an account added later that arrived with its password, a second scan, and removing the phone.
- On an iPhone simulator, the iOS app went through the same with a stand-in computer and the real engine.
- Not tried yet: a real phone with a real computer, and Windows.

| A new account | Paired devices |
| --- | --- |
| ![The question about a new account](https://raw.githubusercontent.com/metalcated/desktop/52eeae3f41de1add0478cf2699c6c6d6cb994945/handoff/pr/new-account-light.png) | ![Paired devices in Settings](https://raw.githubusercontent.com/metalcated/desktop/52eeae3f41de1add0478cf2699c6c6d6cb994945/handoff/pr/paired-devices-dark.png) |

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
