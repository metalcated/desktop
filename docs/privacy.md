# Privacy policy

What Mirador keeps, where it keeps it, what it sends, and to whom. It covers Mirador on Mac, Windows, Linux, iPhone, iPad and Android.

Mirador is made by [metalcated](https://metalcated.dev). There is no Mirador account and no Mirador server that your mail passes through, so metalcated never receives your mail, your contacts, your calendars or your passwords.

Last updated January 1, 2027.

- [Your mail](#your-mail)
- [Accounts and sign-ins](#accounts-and-sign-ins)
- [Calendars](#calendars)
- [Your phone](#your-phone)
- [Reading email](#reading-email)
- [Pictures and contacts](#pictures-and-contacts)
- [Writing help](#writing-help)
- [Assistants](#assistants)
- [Updates](#updates)
- [What a store shows](#what-a-store-shows)
- [Test versions](#test-versions)
- [Telemetry](#telemetry)
- [Deleting what Mirador keeps](#deleting-what-mirador-keeps)
- [Contact](#contact)

## Your mail

- **Your mail stays on your device.** Mirador talks straight to Gmail, Microsoft or your IMAP and SMTP servers; there is no server of its own in between, and your mail goes nowhere else unless you turn on [writing help](#writing-help) or [assistants](#assistants).
- **Encrypted at rest.** Mailboxes, opened threads, counts, the offline queue and snoozes are kept on your device (on a Mac, in `~/Library/Application Support/Mirador/store`). Each record is encrypted with ChaCha20-Poly1305 using a key kept only in the system keychain; the files alone, or a backup of them, are unreadable. Search results are never stored. On an IMAP account, a sent message whose copy the server could not put in Sent is kept in that account's store, encrypted the same way, until Mirador files it in Sent, for up to 14 days, and then deleted; filing it never sends the message again. When an account's sign-in ends, that account's store and its key are deleted; a keychain that cannot be read deletes nothing.
- **Mail kept on this computer.** **Settings › Privacy & Security › Mail on this Mac › Keep mail on this Mac for** sets how far back mail is kept (1 year by default, or 3 months up to Everything), filled in slowly in the background; older mail is deleted. **Clear all** deletes all of it, for every account, with the pictures and the address suggestions, and Apple Contacts data when that is on (which also turns it off); the space it took is given back. An account's page in **Settings › Accounts** clears that account's mail alone, leaving the pictures, Apple Contacts and the other accounts. Your mail stays on the server. What no server has yet stays on this Mac either way, encrypted as before: messages waiting to be sent, messages to send later, changes waiting for the connection, snoozes and reminders. Signing out of the account deletes those too.
- **Desktop widgets.** Mirador's widgets ask the running app what to show and can open nothing else: not your mail, the Keychain or the network. Mirador writes no mail to a file for them, and answers only its own widgets. macOS itself keeps a copy of what each widget you place shows, in your Library folder, so that it can draw it without starting it each time, and Mirador cannot encrypt that copy: with the Inbox widget, it is the sender, subject and time of your newest conversations, never the text of an email. The gallery where you pick a widget shows made-up mail, so until you place one there is nothing to keep.
- **Settings backup.** **Settings › General › Backup** saves your preferences, accounts, signatures and filters in one file, where you choose. Passwords, sign-ins and mail stay out of it. The file is not encrypted.

## Accounts and sign-ins

- **Sign-ins in the keychain.** Sign-ins, refresh tokens and passwords live only in the system keychain: the Keychain on Apple devices, Credential Manager on Windows, the login keyring on Linux and a key in the Android Keystore.
- **Signing in.** Microsoft accounts sign in on Microsoft's own page. Gmail uses an app password you create in your Google account. Other accounts use the password or app password their provider gives you. It goes to that provider's servers alone.
- **Finding your servers.** For an address Mirador doesn't know, it asks the address's own domain how to connect, which sends that domain your address, and looks up the domain's mail servers in your system's DNS. If that finds nothing, it asks Thunderbird's public list, which Mozilla runs, and sends it the domain alone.
- **TLS everywhere.** IMAP and SMTP use rustls with certificates always checked.

## Calendars

- **Calendars.** Mirador talks straight to your calendar's server, and sends its password there alone: a server that points to another site is followed only when you agree. The calendars you add, their events, and changes that wait to be sent are kept on this device in the encrypted store, and their passwords in the Keychain. The link of a shared calendar is kept there too, since anyone who has it can read the calendar. An answer to an invitation is sent by your calendar's server, or by you. For Microsoft calendars you sign in on Microsoft's own page in your browser, and Mirador never sees the password: it asks for your calendars and your address (the `Calendars.ReadWrite` and `User.Read` permissions) and keeps that sign-in in the Keychain. For Google calendars you use an app password you create in your Google account, and it goes to Google's server alone. Adding a Microsoft account for its mail asks for its calendars on the same page, and the calendars then use that account's sign-in.

## Your phone

- **Setting up a phone.** **Settings › Accounts › Set up a phone or computer** shows a code only when you ask for one, for two minutes and one device. The code holds this computer's address on your network and a key used once, never a password. The phone connects straight over your own network, with no server in between, and nothing is sent until you choose **Send** beside the number both screens show. Then your accounts, their passwords and sign-ins, your calendars and Mirador's settings go to that phone, encrypted so that a photo of the code alone cannot open them. What Google signed in to on its own page is not sent.
- **Setting up another computer** works the same way, with a short code that is typed instead of scanned. It is shorter than the QR code, so it is made slow to guess, stops working after 24 wrong tries, and opens nothing without the number both screens show and your **Send**. A new computer also gets Mirador's preferences for a computer, such as shortcuts.
- **Setting up a computer from your phone** goes the other way round: this computer shows the QR code, only when you ask for one, for two minutes and one phone, and waits for the phone on your own network. The code holds this computer's address there and a key used once. Your phone sends nothing until you choose **Send** beside the number both screens show, and what it sends is encrypted. No pairing is kept.
- **Paired phones.** A phone that got your accounts keeps a key made for it, in its own keychain or keystore, and this computer keeps the same key in the Keychain. When you add an account here and say that a phone should have it, Mirador waits for that phone on your own network, and only then: while nothing waits, it listens for no phone. The phone proves that it has the key before it gets anything, neither side says its name or an address where others on the network could read it, and the account's password or sign-in is read only once the phone is there, and sent encrypted. The phone says which accounts it has as hashes, so this computer learns of none that it does not have itself. **Remove** in Settings › Accounts deletes the key. A computer you set up this way is paired too, and while Mirador is open there it asks this computer once a minute, on your own network, whether something waits for it.
- **On iPhone, iPad and Android.** Mail is kept in the same encrypted store and left out of the phone's backups. Sign-ins never sync to other devices. The camera is used only to scan the code your computer shows, and nothing is recorded.
- **New mail alerts.** Mirador has no push server. Nimbra, the app Mirador is based on, gets new mail to phones at once through a server its developer runs. To use it, an app sends that server an ID for the phone, which account it is and a short-lived sign-in key. metalcated removed this from Mirador, so nothing is sent there. Your phone checks your accounts itself in the background, and an alert can come a little later than the mail.

## Reading email

- **Locked-down email.** Mail opens in its original formatting by default: its own HTML in a system web view with scripts off, navigation blocked, and remote scripts, frames, fonts and forms blocked by a content security policy; mail that tries to send you somewhere by itself (a meta refresh) is stopped. Only `http`, `https` and `mailto` links are clickable, and they open in your browser when you click them. `⇧V` switches to the native reader view, which drops scripts, styles and forms.
- **Links to an email.** A link Copy Mirador link makes (`mirador://message/…`) holds only the email's Message-ID, which is written in the email itself: no account, no address, nothing else. Opening one looks in the mail kept on this device first, then asks your own accounts' servers for it (as a search does), and nowhere else. A link only ever opens an email, never archives, deletes or sends it, so a link someone else makes can at most show you your own mail.
- **Remote images.** Loading an image from the sender's server can tell them you opened the mail. They are held back, tracking pixels included, until you click **Load images** over an email, which shows them for that conversation. They load by themselves only where you say so: from a sender or a domain with **Always from** over their email, in one account's mail with **Settings › Reading › Always load images in**, or everywhere with **Load remote images**, which is off by default. In Spam and Trash they always wait, and in conversations with S/MIME encrypted mail those two settings leave them waiting. In the reader view (`⇧V`), images marked as 3 pixels or smaller (the usual tracking pixels) are never fetched there.
- **Unsubscribe.** When you press **Unsubscribe** on a message that offers it, Mirador asks that list to take you off, opens its page or prepares an email for you to send. The sender learns that you asked. Nothing is sent before you press it.

## Pictures and contacts

- **Profile pictures.** To find a sender's picture Mirador asks the sources on in **Settings › Appearance › Profile Pictures**, in their order: Business Logos only for mail that passed DMARC, the others for any mail that did not fail it. **Business Logos** (on by default) asks the sender's main domain for its BIMI logo. **Gravatar** (off until you turn it on) is sent a SHA-256 hash of the sender's address, which is easy to reverse for an address someone already knows or guesses, and sees your IP address, so it can learn who writes to you. **Website Icons** (off until you turn it on) asks the sender's company website for its icon, which shows that site your IP address. **Google Icons** (off until you turn it on) asks Google's favicon service for that same icon, which shows Google the sender's domain and your IP address, so it can learn who writes to you. Each request goes over HTTPS to public addresses only, with size limits. Pictures and misses are kept encrypted like your mail, and **Settings › Privacy & Security › Clear mail kept on this Mac** deletes them.
- **Private picture requests.** In **Settings › Privacy & Security › Profile Pictures**, **Encrypted DNS** (on by default) looks picture sites and their logo records up at a DNS server over an encrypted connection, so your network's resolver and the sender's DNS server do not see them. **DNS server** picks which: Cloudflare (1.1.1.1, unless you pick another), Google, Quad9, AdGuard, Control D, DNS4EU, OpenDNS, or **Custom** for one of your own, over HTTPS (`https://…`) or TLS (`tls://…`). The one picked sees the names looked up and your IP address. Of those that also have a filter, Mirador asks the server without one, except at Quad9 and OpenDNS, which turn away sites known to do harm. Its certificate is always checked, and while it does not answer new pictures don't load: nothing is looked up unencrypted instead. When you pick one, Mirador asks it once for `example.com`, to tell you whether it answers. To find a custom server by its name, your network's resolver is asked for that name alone. This is for pictures only: your mail and calendar servers are found through your system's DNS, as every app's are.
- **Your contacts.** **Apple Contacts** (**Contacts** on Android) is off by default. If you turn it on in **Settings › Privacy & Security**, Mirador asks your device for permission to read your contacts, and uses their names, addresses and photos to suggest people as you write, to find them in search, and to show their photo. They are read on your device and never sent anywhere. A contact's photo is shown on mail unless it failed DMARC. What Mirador keeps from your contacts is encrypted like your mail, and deleted when you turn the setting off, when you take the permission away, when you choose **Clear mail kept on this Mac** in Privacy & Security, and when you sign out of your last account. You can withdraw the permission at any time in your device's settings. Mirador never syncs contacts from Google, Microsoft or any other server.
- **Your account's picture.** For a Microsoft account, Mirador asks Microsoft for your own profile photo (Graph's `/me/photo`, with the `User.Read` permission alone). With **Gravatar** on, it also asks Gravatar for the picture of your own address when the provider has none, which sends Gravatar a hash of that address and your IP address. With **Apple Contacts** on, the photo on your own card is used when the provider has none, read on this device, and Gravatar is then not asked. A picture you choose in **Settings › Accounts** is read from the file you pick, kept encrypted with that account's mail, and never sent anywhere. Your picture shows on your own mail from what is on this device, with no request for it.

## Writing help

Writing help is off until you turn it on, and is covered in full in [Writing help](ai.md).

- **Your choice of model, and nobody else's.** It uses a model on your own computer (Ollama, LM Studio), your own API key (Anthropic, OpenAI, Google's Gemini, another service), or the Claude Code, Codex or Antigravity you installed. Mirador has no server in between and never sees what is sent or answered.
- **Mail leaves your computer only if you choose a provider that isn't on it.** Then the text an action needs goes to that provider, under its terms, and Mirador asks the first time. With a model on your computer, nothing is sent anywhere.
- **Only what's needed, only when asked.** Text you change, or the conversation you reply to or summarize: sender names, dates and text, without addresses, attachments or quoted history. With **Write like me** on (it's off until you turn it on), also the text of up to 10 emails you sent, as examples of how you write: without the addresses they went to, their subject, quoted history, signature or links, and with email addresses written in them masked (names written in them stay). Forwards, drafts, deleted mail, spam and encrypted mail are never used, and Mirador asks again before the first one goes to a provider that isn't on your computer. Nothing is sent in the background, and nothing is kept.
- **Keys stay encrypted.** API keys are kept encrypted like your mail, with the key in the system keychain, and never written to a settings file or the log. Mirador never reads Claude Code's, Codex's or Antigravity's sign-in.
- **The model can only write.** No tools, no files, no other mail, and nothing changes in your message until you put the answer in.
- **Computers only.** The iPhone, iPad and Android apps have no writing help and no assistants.

## Assistants

Assistants are off until you turn them on, and are covered in full in [Assistants](assistants.md).

- **Mail an assistant reads leaves your computer.** With assistants on, the mail of the accounts you allow goes to that assistant's provider (Anthropic for Claude, for example), under its terms. Mirador never trains on your mail and sends nothing to a server of its own.
- **Only what you allow.** Each account allows nothing until you choose its level in **Settings › Assistants MCP**: Read, Triage, Drafts or Send. Each new assistant is asked about once, and **Recent activity** lists everything assistants did, without the text of any message.
- **Nothing sent without you.** A message an assistant wants to send opens in Mirador, whole, and goes only when you press Send there; you can still undo it for a few seconds after.

## Updates

Every copy of Mirador looks for a newer version by itself, at the place it came from. The question says nothing about you, your mail or your device, and metalcated never learns who has Mirador or which version they run, except from people who [test it](#test-versions) or [review it](#what-a-store-shows): GitHub shows only how often a file was downloaded, a store shows [totals without names](#what-a-store-shows), and metalcated's own server, which Linux copies ask, keeps no record of checks and downloads. Where Mirador isn't out yet, the answer is always that nothing is newer.

- **On a computer,** Mirador asks a minute after opening and every six hours after that: its [GitHub releases](https://github.com/metalcated/mirador-desktop/releases) on a Mac and on Windows, and metalcated's download server, `downloads.metalcated.dev`, on Linux. A copy from the Microsoft Store asks the Store instead.
- **On a phone or tablet,** it asks when you open it, at most every six hours: the App Store on an iPhone or iPad, and on Android Google Play if it came from there, or else its [GitHub releases](https://github.com/metalcated/mirador-android/releases).
- **Who sees the question.** The one that is asked (GitHub, Apple, Google, Microsoft, or metalcated's download server) sees your IP address, as any website does. The download server uses it to answer and doesn't write it down, unless it refuses the request: one of far too many in a short time, or one for something it doesn't offer, such as a hidden file or an upload. Then it keeps the address, the time and what was asked for, to find out who misuses it, and deletes them after about 30 days. Mirador never asks for such things. A store also knows its own customers, under its own privacy policy.
- **Who installs it.** A copy you downloaded installs the next version on a computer by itself, and only if its checksum and its signature match. A store installs its own. On Linux, a .deb or .rpm adds metalcated's download server to your system's software sources, and your system installs the next version from there, only if its signature matches. Any other copy only tells you, and opens the page to get it from.
- **Turning it off.** On a computer, turn off **Settings › General › Update automatically**. The phones have no switch. A Linux system with the .deb or .rpm also asks the download server when it looks for its own updates: turn Mirador's source off in the system's software sources to stop that.

## What a store shows

A store tells every developer how their app is doing. Mirador adds nothing to it.

- **In the App Store:** how many people saw Mirador there, opened its page and downloaded it, by country, kind of device and system version, and which app or website led them to it. Only from people who share analytics with app developers in their device's settings: how many use it and how often, how many removed it, and crash reports, which say what went wrong and on what kind of device. These are totals, without names.
- **In the Microsoft Store:** how many people looked at Mirador, installed it, use it and removed it, by country, kind of device, Windows version and Mirador version; how long it is used; how many of them are in each age group and of each gender, as far as they told Microsoft; and crash reports, which say what went wrong and on what kind of device. These are totals, without names.
- **If you write a review:** your name as the store shows it, your country, the version you had, the date and what you wrote.

## Test versions

metalcated invites people to try Mirador before it is out: on iPhone and iPad through Apple's TestFlight, on Android through Google Play's internal and closed testing, and on Windows through the Microsoft Store. It is your choice to join, and metalcated then learns that you run Mirador, because these services tell every developer about their testers.

- **What TestFlight shows metalcated:** the name and email address you were invited with, your device's model, system version and language, which test version you have, how often you opened it and how often it crashed, with the crash report. What you send with TestFlight's feedback comes with more about the device, such as its time zone and free space. [Apple's page on TestFlight](https://www.apple.com/legal/privacy/data/en/test-flight/) has the whole list.
- **What Google Play shows metalcated:** the address of the Google account you were invited with, the feedback you write there, how many devices have a test version and which models they are, and crash reports from phones that share usage and diagnostics with Google, without saying whose they are.
- **What the Microsoft Store shows metalcated:** the same [totals](#what-a-store-shows) as for everyone. metalcated also has the address of the Microsoft account you asked to be invited with, and with few testers, totals can say something about you.
- **What none of them shows:** your mail, your accounts and your passwords. All of this comes from Apple, Google and Microsoft: Mirador itself adds nothing to it and sends no more than any other copy.
- **What it is for:** finding and fixing what goes wrong, and nothing else.
- **Leaving:** on iPhone and iPad, open Mirador in the TestFlight app and choose **Stop Testing**. On Android, open the link you joined with and leave the test there. On Windows, uninstall Mirador and [ask metalcated](#contact) to take your address off the list.

## Telemetry

Mirador sends no telemetry: no usage counts, no crash reports, no advertising and no ID for you or your device. Mirador has no newsletter either, so it never asks for your address.

**We removed Nimbra's.** Nimbra, the app Mirador is based on, counts how often it is opened: each time, it sends its version and your system's version to an analytics service (PostHog), unless you turn that off. Mirador took the code for that out of its computer and phone apps, along with the **Anonymous usage counts** switch in Settings. If Mirador ever sends anything like it, this page will say what before it does.

## Deleting what Mirador keeps

- **On a computer,** **Clear all** in **Settings › Privacy & Security** deletes the mail Mirador keeps, for every account.
- **On a phone,** **Clear mail kept on this iPhone** (or **this phone**) in **Settings › Privacy & Security** does the same.
- **Signing out** of an account deletes its mail, its sign-in and what waits to be sent from it on that device.

Your mail stays with your provider either way. metalcated has no copy of it to delete.

## Contact

Ask about privacy with the [contact form](https://metalcated.dev/contact). Leave out passwords, app passwords and private mail. The [website's privacy policy](https://metalcated.dev/privacy) covers what the form stores. Report a security problem [privately on GitHub](https://github.com/metalcated/mirador-desktop/security/advisories/new).

When this policy changes, the new text and its date appear here, and [its history](https://github.com/metalcated/mirador-desktop/commits/main/docs/privacy.md) stays on GitHub.

Mirador is based on [Nimbra](https://github.com/nimbra-mail/desktop) by Luan Gjokaj. The Nimbra project doesn't run Mirador. The [terms](terms.md) cover using the app.
