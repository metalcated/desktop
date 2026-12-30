# What Mirador changes

What is different here from [Nimbra](https://github.com/nimbra-mail/desktop), release by release. Nimbra's own changes
are in [CHANGELOG.md](CHANGELOG.md), which Mirador leaves as it is.

A change goes under Unreleased as it lands, in words for the people who use the app. `scripts/fork-release` turns that
section into the release's notes.

## [Unreleased]

Everything in Nimbra 0.1.88, and:

### New

- **A calendar beside your mail.** Month, week, day and agenda, with events, guests, reminders and invitations answered
  where you read them. Microsoft 365, Google (with an app password), iCloud, Fastmail and any other CalDAV server, a
  calendar shared by link, or one kept only on this computer. A Microsoft account brings its calendars with its mail.
- **Set up your phone with a QR code.** Settings › Accounts shows a code that the phone app scans, and your accounts go
  over your own network, signed in and encrypted. Accounts you add later can follow to the phones you paired.
- **Set up another computer with a short code.** The same place shows 16 letters and digits to type on another Mac,
  Windows or Linux computer. It gets your accounts, calendars and settings, signed in.
- **Set up a computer from your phone.** The new computer shows a QR code, and Mirador on your phone scans it and sends
  the accounts you pick, over your own network and encrypted.
- **Remote images wait until you ask.** Images in emails load only for the senders, domains and accounts you choose.
- **Filters that say exactly which mail.** Contains, is, starts or ends with, at a domain or a pattern, each with its
  opposite, all or any of the lines, and exceptions. Right-click a message for Filter messages like this. Filters follow
  a folder you rename.
- **Design a signature.** Settings › Composing builds one from your details, a photo, a logo, links and a button, with a
  preview on light and dark mail.
- **Reply and forward from the list.** Right-click a conversation. Reply with attachments takes its files along.
- **A slim sidebar.** Your accounts, mail, the calendar and Settings as a strip of icons at the left.
- **Folders inside Inbox.** Right-click Inbox for New folder inside.
- **Pick who answers encrypted DNS.** Seven servers, or one of your own over HTTPS or TLS.
- **Always looks for updates.** Every copy checks the place it came from: Mirador's page on GitHub, its own download
  server on Linux, or the Microsoft Store. A download installs the next version by itself, and on Linux
  your system updates a .deb or .rpm. Any other copy says that one is there and opens its page. The check says nothing
  about you, your mail or your computer.

### Changed

- **The sidebar's transparency is yours to set.** A switch, and a slider for how much shows through. Off, it is exactly
  your theme's color.
- **Flat colors everywhere.** No gradients or glows, in every theme.
- **A new icon**, a sealed envelope.
- **Sidebar icons in one color or several**, with every theme.
- **A click outside no longer closes Add account.**

### Fixed

- A folder inside another shows the color you gave it.
- On Linux, the window no longer redraws without end while a mail provider has Mirador wait.
- On Linux, the .deb installs on Ubuntu 22.04 too.
- Conversations over 256 MB no longer stop the mail download at 99%.
