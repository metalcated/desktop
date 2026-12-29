# Privacy and security

What Mirador keeps, where it keeps it, what it sends, and to whom.

- [Your mail and your Mac](#your-mail-and-your-mac)
- [Writing help](#writing-help)
- [Assistants](#assistants)
- [Telemetry](#telemetry)

## Your mail and your Mac

- **Your mail stays on your Mac.** Mirador talks straight to Gmail, Microsoft or your IMAP and SMTP servers; there is no server of its own in between, and your mail never goes anywhere else.
- **Encrypted at rest.** Mailboxes, opened threads, counts, the offline queue and snoozes are kept in `~/Library/Application Support/Mirador/store`. Each record is encrypted with ChaCha20-Poly1305 using a key kept only in the system keychain (`mirador` / `store-key`); the files alone, or a backup of them, are unreadable. Search results are never stored. On an IMAP account, a sent message whose copy the server could not put in Sent is kept in that account's store, encrypted the same way, until Mirador files it in Sent, for up to 14 days, and then deleted; filing it never sends the message again. When an account's sign-in ends, that account's store and its key are deleted; a keychain that cannot be read deletes nothing.
- **Mail kept on this Mac.** **Settings › Privacy & Security › Mail on this Mac › Keep mail on this Mac for** sets how far back mail is kept (1 year by default, or 3 months up to Everything), filled in slowly in the background; older mail is deleted. **Clear all** deletes all of it, for every account, with the pictures and the address suggestions, and Apple Contacts data when that is on (which also turns it off); the space it took is given back. An account's page in **Settings › Accounts** clears that account's mail alone, leaving the pictures, Apple Contacts and the other accounts. Your mail stays on the server. What no server has yet stays on this Mac either way, encrypted as before: messages waiting to be sent, messages to send later, changes waiting for the connection, snoozes and reminders. Signing out of the account deletes those too.
- **Secrets in the Keychain.** Sign-ins, refresh tokens and passwords live only in the system keychain. OAuth client files stay in `~/.config/mirador`, never in the repo.
- **Calendars.** Mirador talks straight to your calendar's server, and sends its password there alone: a server that points to another site is followed only when you agree. The calendars you add, their events, and changes that wait to be sent are kept on this Mac in the encrypted store, and their passwords in the Keychain. The link of a shared calendar is kept there too, since anyone who has it can read the calendar. An answer to an invitation is sent by your calendar's server, or by you. For Google and Microsoft calendars you sign in on their own page in your browser, and Mirador never sees the password: it asks for your calendars and your address (with Microsoft, the `Calendars.ReadWrite` and `User.Read` permissions), never for your mail, and keeps that sign-in in the Keychain. Adding a Microsoft account for its mail asks for its calendars on the same page, and the calendars then use that account's sign-in.
- **Setting up a phone.** **Settings › Accounts › Set up your phone** shows a code only when you ask for one, for two minutes and one phone. The code holds this computer's address on your network and a key used once, never a password. The phone connects straight over your own network, with no server in between, and nothing is sent until you choose **Send** beside the number both screens show. Then your accounts, their passwords and sign-ins, your calendars and Mirador's settings go to that phone, encrypted so that a photo of the code alone cannot open them. What Google signed in to on its own page is not sent.
- **Paired phones.** A phone that got your accounts keeps a key made for it, in its own keychain or keystore, and this computer keeps the same key in the Keychain. When you add an account here and say that a phone should have it, Mirador waits for that phone on your own network, and only then: while nothing waits, it listens for no phone. The phone proves that it has the key before it gets anything, neither side says its name or an address where others on the network could read it, and the account's password or sign-in is read only once the phone is there, and sent encrypted. The phone says which accounts it has as hashes, so this computer learns of none that it does not have itself. **Remove** in Settings › Accounts deletes the key.
- **Locked-down email.** Mail opens in its original formatting by default: its own HTML in a system web view with scripts off, navigation blocked, and remote scripts, frames, fonts and forms blocked by a content security policy; mail that tries to send you somewhere by itself (a meta refresh) is stopped. Only `http`, `https` and `mailto` links are clickable, and they open in your browser when you click them. `⇧V` switches to the native reader view, which drops scripts, styles and forms.
- **Links to an email.** A link Copy Mirador link makes (`mirador://message/…`) holds only the email's Message-ID, which is written in the email itself: no account, no address, nothing else. Opening one looks in the mail kept on this Mac first, then asks your own accounts' servers for it (as a search does), and nowhere else. A link only ever opens an email, never archives, deletes or sends it, so a link someone else makes can at most show you your own mail.
- **Remote images.** Loading an image from the sender's server can tell them you opened the mail. They are held back, tracking pixels included, until you click **Load images** over an email, which shows them for that conversation. They load by themselves only where you say so: from a sender or a domain with **Always from** over their email, in one account's mail with **Settings › Reading › Always load images in**, or everywhere with **Load remote images**, which is off by default. In Spam and Trash they always wait, and in conversations with S/MIME encrypted mail those two settings leave them waiting. In the reader view (`⇧V`), images marked as 3 pixels or smaller (the usual tracking pixels) are never fetched there.
- **Desktop widgets.** Mirador's widgets ask the running app what to show and can open nothing else: not your mail, the Keychain or the network. Mirador writes no mail to a file for them, and answers only its own widgets. macOS itself keeps a copy of what each widget you place shows, in your Library folder, so that it can draw it without starting it each time, and Mirador cannot encrypt that copy: with the Inbox widget, it is the sender, subject and time of your newest conversations, never the text of an email. The gallery where you pick a widget shows made-up mail, so until you place one there is nothing to keep.
- **Profile pictures.** To find a sender's picture Mirador asks the sources on in **Settings › Appearance › Profile Pictures**, in their order: Business Logos only for mail that passed DMARC, the others for any mail that did not fail it. **Business Logos** (on by default) asks the sender's main domain for its BIMI logo. **Gravatar** (off until you turn it on) is sent a SHA-256 hash of the sender's address, which is easy to reverse for an address someone already knows or guesses, and sees your IP address, so it can learn who writes to you. **Website Icons** (off until you turn it on) asks the sender's company website for its icon, which shows that site your IP address. **Google Icons** (off until you turn it on) asks Google's favicon service for that same icon, which shows Google the sender's domain and your IP address, so it can learn who writes to you. Each request goes over HTTPS to public addresses only, with size limits. Pictures and misses are kept encrypted like your mail, and **Settings › Privacy & Security › Clear mail kept on this Mac** deletes them.
- **Private picture requests.** In **Settings › Privacy & Security › Profile Pictures**, **Encrypted DNS** (on by default) looks picture sites and their logo records up at a DNS server over an encrypted connection, so your network's resolver and the sender's DNS server do not see them. **DNS server** picks which: Cloudflare (1.1.1.1, unless you pick another), Google, Quad9, AdGuard, Control D, DNS4EU, OpenDNS, or **Custom** for one of your own, over HTTPS (`https://…`) or TLS (`tls://…`). The one picked sees the names looked up and your IP address. Of those that also have a filter, Mirador asks the server without one, except at Quad9 and OpenDNS, which turn away sites known to do harm. Its certificate is always checked, and while it does not answer new pictures don't load: nothing is looked up unencrypted instead. When you pick one, Mirador asks it once for `example.com`, to tell you whether it answers. To find a custom server by its name, your network's resolver is asked for that name alone. This is for pictures only: your mail and calendar servers are found through your system's DNS, as every app's are.
- **Apple Contacts.** **Apple Contacts** is off by default. If you turn it on in **Settings › Privacy & Security**, Mirador asks macOS for permission to read your contacts, and uses their names, addresses and photos to suggest people as you write, to find them in search, and to show their photo. They are read on your Mac and never sent anywhere. A contact's photo is shown on mail unless it failed DMARC. What Mirador keeps from your contacts is encrypted like your mail, and deleted when you turn the setting off, when you take the permission away, when you choose **Clear mail kept on this Mac** in Privacy & Security, and when you sign out of your last account. You can withdraw the permission at any time in System Settings › Privacy & Security › Contacts. Mirador never syncs contacts from Google, Microsoft or any other server.
- **Your account's picture.** Mirador asks your provider for your own profile photo (Google's People API; Microsoft Graph's `/me/photo`, with the `User.Read` permission alone). With **Gravatar** on, it also asks Gravatar for the picture of your own address when the provider has none, which sends Gravatar a hash of that address and your IP address. With **Apple Contacts** on, the photo on your own card is used when the provider has none, read on this Mac, and Gravatar is then not asked. A picture you choose in **Settings › Accounts** is read from the file you pick, kept encrypted with that account's mail, and never sent anywhere. Your picture shows on your own mail from what is on this Mac, with no request for it.
- **TLS everywhere.** IMAP and SMTP use rustls with certificates always checked.
- **Updates.** Downloaded builds look for a new version at `github.com/metalcated/mirador-desktop/releases/latest/download/latest.json` a minute after opening and every six hours after that; that request carries nothing about you or your mail. A new version is downloaded from GitHub and only kept if its checksum matches, it is signed with Mirador's Developer ID (Team 62TSR9B3L6) and notarized by Apple, and it is the version it says. Then the sidebar offers **Restart**, and it replaces the old app when Mirador quits. Turn it off in **Settings › General › Update automatically**; builds you make yourself never update.
- **No newsletter.** Mirador has none, so it never asks for your address. What would ask is in [`src/news.rs`](../src/news.rs), switched off.
- **Telemetry: two anonymous counts, nothing else.** See [Telemetry](#telemetry) for exactly what is sent and how to turn it off.

## Writing help

Writing help is off until you turn it on, and is covered in full in [Writing help](ai.md).

- **Your choice of model, and nobody else's.** It uses a model on your own computer (Ollama, LM Studio), your own API key (Anthropic, OpenAI, another service), or the Claude Code or Codex you installed. Mirador has no server in between and never sees what is sent or answered.
- **Mail leaves your computer only if you choose a provider that isn't on it.** Then the text an action needs goes to that provider, under its terms, and Mirador asks the first time. With a model on your computer, nothing is sent anywhere.
- **Only what's needed, only when asked.** Text you change, or the conversation you reply to or summarize: sender names, dates and text, without addresses, attachments or quoted history. With **Write like me** on (it's off until you turn it on), also the text of up to 10 emails you sent, as examples of how you write: without the addresses they went to, their subject, quoted history, signature or links, and with email addresses written in them masked (names written in them stay). Forwards, drafts, deleted mail, spam and encrypted mail are never used, and Mirador asks again before the first one goes to a provider that isn't on your computer. Nothing is sent in the background, and nothing is kept.
- **Keys stay encrypted.** API keys are kept encrypted like your mail, with the key in the system keychain, and never written to a settings file or the log. Mirador never reads Claude Code's or Codex's sign-in.
- **The model can only write.** No tools, no files, no other mail, and nothing changes in your message until you put the answer in.

## Assistants

Assistants are off until you turn them on, and are covered in full in [Assistants](assistants.md).

- **Mail an assistant reads leaves your Mac.** With assistants on, the mail of the accounts you allow goes to that assistant's provider (Anthropic for Claude, for example), under its terms. Mirador never trains on your mail and sends nothing to a server of its own.
- **Only what you allow.** Each account allows nothing until you choose its level in **Settings › Assistants MCP**: Read, Triage, Drafts or Send. Each new assistant is asked about once, and **Recent activity** lists everything assistants did, without the text of any message.
- **Nothing sent without you.** A message an assistant wants to send opens in Mirador, whole, and goes only when you press Send there; you can still undo it for a few seconds after.

## Telemetry

Mirador has telemetry, and this is all of it. We count two things: how many computers open Mirador each day, and how many times a day it is opened. That's how we know whether anyone uses it.

**What is sent.** Each time an official build of Mirador is launched, it sends this one event to [PostHog](https://posthog.com), hosted in the EU:

```json
{
  "api_key": "<Mirador's PostHog project key: public, and can only send events>",
  "event": "app_opened",
  "distinct_id": "<random, new for every event>",
  "properties": {
    "first_today": true,
    "app_version": "0.1.0",
    "os": "macos",
    "os_version": "26",
    "macos_version": "26",
    "$process_person_profile": false,
    "$geoip_disable": true
  }
}
```

- `os` is `macos`, `windows` or `linux`, and `os_version` its major version (`26`, `11`), or on Linux the distribution and its version (`ubuntu 26.04`). `macos_version` is only on Mac events, for older charts.
- `first_today` is true on the first launch of the day on that computer. Counting those gives daily users; counting every event gives opens. The day of the last launch is kept on your computer in `last-opened` (`~/Library/Application Support/Mirador` on a Mac, `%APPDATA%\Mirador` on Windows, `~/.local/share/mirador` on Linux), and never sent.
- `distinct_id` is random and new every time, so two launches can't be linked to each other or to you.
- `$process_person_profile: false` tells PostHog to keep no profile, and `$geoip_disable: true` to skip working out where you are. The project is also set to discard IP addresses.

**What is never sent.** Your name, your addresses, your accounts or which providers you use, anything about your mail (senders, subjects, counts, labels), what you do in the app, crash data, or any ID that lasts beyond one event.

**When it isn't sent.** When you turn off **Settings › Privacy & Security › Anonymous usage counts**; in debug builds and test runs; in builds made without `MIRADOR_POSTHOG_KEY`, which includes any build you make yourself; and whenever you're offline (that launch just isn't counted).

**Check it yourself.** [`src/usage.rs`](../src/usage.rs) is the whole thing, and a test there fails if the event ever carries anything more.
