<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYUJCGCpGEjU88cxiWgReDCt)_

## Problem

A phone set up by scanning a computer's code got the accounts the computer had that day. One added on the computer later had to be typed in on the phone, or another scan would have replaced the phone's preferences.

## Change

- A scan also pairs the phone with the computer: the computer hands it a key with the sign-ins, and both keep it in their keychain.
- An account added later can wait for a paired phone. The computer listens on the local network only while something waits. The phone proves that it has the key, says what it has, and gets the rest sealed.
- For each account and phone the computer keeps whether it is there, waits, or is not to go.
- A code scanned again adds only what the phone does not have, and leaves its preferences and accounts as they are. What a phone says it has are hashes, so a computer learns of no account it does not have itself.
- A Google account's calendars open with an app password on phones, also those that come from a computer (`nimbra-calendar` at the desktop app's current commit).

**Breaking:** `phone_setup::receive` takes a `Hello`, `SignIns` has `pairing`, and `Settings` has three new fields. Codes are of a new version: an older phone app says that it needs an update, and a new one still reads older codes. The Swift and Kotlin APIs only gain calls.

## Verification

- On Linux: nimbra-core 1,858 passed, nimbra-ffi 207 passed, none failed (88 live tests ignored). Clippy and fmt clean.
- The desktop app's own dialog in one process and the Android app's model with this engine in another: a first scan, an account added later that arrived with its password, a second scan, and both ways of ending a pairing.
- Not tried yet: a real phone with a real computer.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfRvzKJpYvV4YTA2Wr
