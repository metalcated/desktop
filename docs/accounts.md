# Connecting your mail

Mirador works with Gmail and Google Workspace, Outlook.com and Microsoft 365, Fastmail and any JMAP server, and any IMAP account. Add one from the welcome screen, or later from **Settings › Accounts**.

- [Gmail](#gmail)
- [Gmail with an app password](#gmail-with-an-app-password)
- [Other providers](#other-providers)
- [Several accounts](#several-accounts)
- [Set up a phone or computer](#set-up-a-phone-or-computer)

## Gmail

The builds on the Releases page sign in to Google and Microsoft as they are. The steps below are for building Mirador yourself.

1. In Google Cloud Console, create a project, enable the Gmail API, and create an OAuth client of type "Desktop app". Keep the consent screen in Testing mode and add yourself as a test user.
2. Put the client in `~/.config/mirador/oauth.env` (mode 600), never in the repo:

   ```sh
   MIRADOR_GOOGLE_CLIENT_ID=...
   MIRADOR_GOOGLE_CLIENT_SECRET=...
   ```

3. `cargo run`, then click **Google** on the welcome screen (or, as [Google's card asks for an app password](#gmail-with-an-app-password), **Use Google sign-in** under the Gmail form). Google opens in your browser.

Mirador asks for the `gmail.modify` scope only. It covers reading, archiving, labelling and sending; it does not allow permanent deletion (the first permanent delete in Trash asks Google for that permission, and every one asks for confirmation). Mirador sends only when you press Send. Signing in again takes only that same Google account: another one picked in the browser is refused before anything is saved.

Your Google profile photo comes from the People API (turn it on in your Cloud project), which tells your own photo from the letter Google draws.

### Account pictures

Each account shows a picture in the sidebar, the composer's From and Settings: the one you chose, else your provider's profile photo (Google's, or Microsoft's for Outlook and Microsoft 365), else the photo on your own card in Apple Contacts when it lists the account's address and [Apple Contacts](#apple-contacts) is on (read on this Mac; Gravatar is then not asked), else the Gravatar of your address while **Gravatar** is on in **Settings › Appearance › Profile Pictures**, else your initial. Click an account's picture in **Settings › Accounts** to choose one of your own: a PNG, JPEG, GIF or WebP of at most 1 MB for that account, kept encrypted on this Mac, sent nowhere, and kept when you clear the mail kept on this Mac. Hovering a chosen picture shows an × in place of the provider's badge, which removes it and shows the provider's again. A Microsoft account signed in before Mirador asked for your profile shows its photo once you sign in to it again: **Sign in again** in its row opens Microsoft in your browser, from the main window.

Your own mail wears your account's picture: in Sent, Drafts and anything waiting to be sent, and on your own messages in a conversation. Mail that arrives with your address in its From shows it only when it passed DMARC, so a forged message from "you" never looks like yours. This uses what is already on this Mac: nothing is asked of the network for it.

## Gmail with an app password

Reading and sending Gmail with Google's own sign-in needs restricted scopes. An app that asks everyone for them has to be reviewed by Google, with a yearly CASA security assessment, and until then Google lets at most **100 people ever** grant it access. Mirador hasn't been through that review. With a client of your own, in Testing mode, Google's sign-in works for the test users you list.

So new Gmail accounts are added with an [app password](app-passwords.md#gmail), over IMAP and SMTP, while `GOOGLE_SIGN_IN_FOR_NEW` in `src/add_account.rs` is `false`:

- **Welcome screen.** With no account yet, it shows the same cards as Add account: **Google** opens the Gmail form, **Microsoft** opens Microsoft's sign-in, and **Another address** opens the form for any other address. Back (or Escape) on a form returns to the cards.
- **Add account.** The **Google** card opens the Gmail form instead of Google's page: the address, an **App password** field and a **How?** link to the steps. Gmail's servers are known, so none are asked for. **Back** goes back to the cards. Settings › Accounts › Add account works the same way.
- **A Gmail address with no password** asks for the app password, with **How?**, instead of opening Google's page.
- **Signed in with Google before?** Under the Gmail form, **Use Google sign-in** opens Google's page as before. While Mirador waits on Google's page from the welcome screen, **Stuck on Google's page? Use an app password** gives up on it and opens the Gmail form.
- **Sign in again** for an account that signed in with Google keeps using Google's page.

App passwords need 2-Step Verification on. Work and school accounts, accounts with Advanced Protection, and accounts that use only security keys can't make one, so a new Google Workspace account of that kind can't be added this way.

Once Google has reviewed Mirador, set `GOOGLE_SIGN_IN_FOR_NEW` to `true`: the Google card, the welcome screen and a Gmail address with no password go back to Google's page.

## Other providers

**Add account** takes Google, or any address with a password (Zoho, iCloud, Fastmail, Yahoo, a company's own server). A Gmail or Google Workspace address can also be added this way with an [app password](https://myaccount.google.com/apppasswords), over IMAP and SMTP; Mirador says so if Google wants one rather than your Google password. Yahoo and AOL take only an app password, never the account's own; when theirs is turned down, Mirador says so, and its **How?** link opens [the steps for each provider](app-passwords.md). Mirador finds the servers from the address (or you type them), checks that both take the password, and keeps the password in the keychain. A custom domain hosted at Google, Microsoft or Zoho is recognised from its mail (MX) records.

Fastmail, and any server with JMAP (Stalwart and others), works under **Another address**. Fastmail takes the address and an API token in place of the password ([Fastmail's page for one](https://app.fastmail.com/settings/security/tokens); give it Mail, and Email submission to send). Other servers take your password, or an app password or API key where the server makes them, all in the one field. Mirador finds the JMAP session from the address: Fastmail's for its domains and for a domain whose mail Fastmail runs, else where the domain's `_jmap._tcp` record points, the domain's own `.well-known/jmap`, or its `mail.` server. A server of another organization than the address's, named only by DNS or reached through a redirect, is shown by name, and Mirador sends it nothing until you agree to it. When it can't be found, **Set up manually** under the form opens the server fields, where the **Protocol** switch picks **IMAP** or **JMAP**; for JMAP, type the server (a host name or its session URL) and the user name. A server of another organization typed there is shown by name too. It checks that the token or password can read and send as that address, and keeps it in the keychain. Under an auto-detected JMAP form, **Use IMAP instead** (**Use a password instead** for Fastmail) adds the account over IMAP. When a token is revoked or a password changes, **Sign in again**, or **New token** in Settings › Accounts, asks for whichever the account uses.

Such an account's folders are its labels and archiving moves to its Archive folder. New mail arrives at once where the server can say so (IMAP IDLE), for up to five accounts at a time (the others are checked as often as you set in Settings), and only what changed is asked for (CONDSTORE).

### Mailbox behaviors

An account's page in **Settings › Accounts** (its pencil) has **Mailbox behaviors**: which of its folders are Archive, Trash, Spam, Sent and Drafts, each **Server default** until you pick one (a Gmail account picks only Archive, which can also add a label). An IMAP account whose server has no Sent folder says so in the notice after each message it sends, and the notice's **Choose Sent folder** button opens this. Until then, Mirador keeps a copy of each message sent (encrypted, on this Mac, for up to 14 days); once you pick a folder, it files the copies there at once, without sending anything again.

Mailboxes shared with you, such as a team's or a colleague's that you were given access to on the server, show under **Shared** in the sidebar, after the account's own folders: one row per mailbox, which folds its folders away, with its Inbox, Drafts, Sent, Archive, Spam and Trash first and its other folders under them. That works on JMAP servers (each mail account the session lists besides your own) and on IMAP servers with shared folders (the "other users" and "shared" namespaces). In a shared mailbox you can read and reply (from your own address), mark read or unread, star, archive with Done, delete, report spam and move mail between that mailbox's own folders. Its mail stays there: it is not in All inboxes, your Inbox, Sent, Drafts, Done, All Mail, Starred or search, nor in the unread badge or notifications. Not yet: moving mail between your own folders and a shared mailbox, or between two shared mailboxes.

An IMAP account signed in with a password can switch to JMAP when its server offers it. Open the account in **Settings › Accounts** (its pencil) and select **Check for JMAP** in Sign-in: Mirador asks the server only then, never on its own. If the server has JMAP, select **Switch to JMAP** to open the sign-in form; otherwise the row says so, and you can check again. Finish queued work, scheduled sends and snoozes first. Sign in to switch: the account keeps its place, aliases and signatures, the IMAP sign-in and the mail kept for it are removed from this device, and Mirador downloads the mail again. If you use Assistants, grant access again for the switched account.

Outlook.com, Hotmail and Microsoft 365 sign in with Microsoft in the browser (the **Microsoft** card in Add account). That needs `MIRADOR_MICROSOFT_CLIENT_ID` (an app registered with Microsoft) in `~/.config/mirador/oauth.env`; the sign-in is kept in the keychain, and IMAP and SMTP use it (XOAUTH2). The same sign-in brings the account's [calendars](guide.md#calendar): Microsoft's page asks for `Calendars.ReadWrite` too, or not when you choose **Add the mail alone** after the sign-in was turned down.

## Calendars of Google and Microsoft

The [calendar](guide.md#calendar) signs in to Google and Microsoft with the same clients in `~/.config/mirador/oauth.env` as mail does. A Microsoft account added for its mail brings its calendars with it; any other is a sign-in of its own that asks for the calendars alone. Without a client, **Add a calendar** doesn't show Microsoft, and asks for an [app password](#google-calendars-with-an-app-password) for Google. When you build Mirador yourself:

- **Microsoft.** In the [Entra admin center](https://entra.microsoft.com), register an app for "Accounts in any organizational directory and personal Microsoft accounts". Under Authentication, add the platform "Mobile and desktop applications" with `http://localhost`. Its Application (client) ID is `MIRADOR_MICROSOFT_CLIENT_ID`; it needs no secret. Mirador asks for `Calendars.ReadWrite` and `User.Read` of Microsoft Graph, and the calendars are read and changed there.
- **Google.** In the project of your OAuth client, enable the **CalDAV API** (it is a different one from the Google Calendar API). Mirador asks for the `calendar` scope and your address. While the consent screen is in Testing, Google ends each sign-in after 7 days, and the calendar asks you to sign in again; publishing the app ends that, with a warning page to click through until Google has verified it. For your own account alone, choose the user type **Personal** as you set up the consent screen: it takes only the Google account that made the project, with neither the warning nor the 7 days, and can't be changed later.

The refresh token is kept in the keychain, and is not the one of the account's mail. Signing out of a Google account's mail ends all of Mirador's access at Google, so its calendars then ask you to sign in again too.

### Google calendars with an app password

A Google account can also sign in to its calendars with an app password, the same one as its mail (`Kind::Dav` at `www.google.com/calendar/dav/<address>/user`). No client is needed, they can be changed from Mirador, and a phone set up from here gets them signed in. Google's current CalDAV address takes only its own sign-in page, and Google calls the one used here deprecated: should it close, Mirador says that Google did not open the calendars, and the secret link and a client of your own are the ways left. Accounts that can't make app passwords can't use it.

## Apple Contacts

**Settings › Privacy & Security › Apple Contacts** is off until you turn it on. Turning it on asks macOS for permission to read your contacts, the first time only. While it is on, Mirador uses their names, addresses and photos to suggest people as you write, to find them in search, and to show their photo on mail that passed DMARC; the photo on your own card becomes an account's picture when its provider has none. Contacts are read on this Mac and never sent anywhere; Mirador never syncs contacts from Google, Microsoft or any other server. They are read again moments after Contacts changes, and when Mirador comes to the front (every 15 minutes at most).

The row says how many contacts are kept, or what is wrong in a full sentence: if macOS was told no, **Open System Settings** goes to Privacy & Security › Contacts to allow it; if they could not be read, **Try Again** reads them again. What Mirador keeps from your contacts is encrypted like your mail, and deleted when you turn the switch off, when you take the permission away in System Settings, when you choose **Clear mail kept on this Mac** in Privacy & Security, and when you sign out of your last account (the last two also turn the switch off).

## Several accounts

Switch from the slim sidebar at the window's left edge, or from the Accounts list in the sidebar (**Settings › Appearance › Sidebar** picks whether both show). Each account has its own sign-in in the keychain and its own encrypted store and key; Sign out removes only that account. Signing out of, or removing, a Google account also ends Mirador's access at Google, so Mirador leaves the Third-party apps list in your Google Account (on every Mac where that Google account is in Mirador, which then asks to sign in again). With several accounts, **Settings › Composing › Send new messages from** picks the account a new message is written from on All inboxes and from links in other apps (the first account until you pick one); its profile is at the bottom of the sidebar. In a single account, a new message is from that account's own address. Drag an account by its handle in Settings › Accounts to change the order the sidebar and From list them in.

To stop using an account for a while without signing out, turn it off with the switch beside it in **Settings › Accounts**. Mirador then stops checking it: it leaves the sidebar, All inboxes, search, the From list, notifications and the Dock badge, and new messages are not sent from it. Its sign-in, the mail kept for it and its settings (signatures, color, aliases) stay on this device, and it keeps its place in the list. Turn the switch on again and it is connected and checked again, so whatever arrived meanwhile comes in. The last account that is on can't be turned off, and an account with a message still being sent waits until it is sent. Turning off the account shown switches to another first, so changes made offline wait in its store until it is on again. Adding the same address again with the same kind of sign-in (Google, Microsoft, a password or JMAP) turns it back on. Signing out of the only account that is on turns the first account that is off back on and shows it. **Clear mail kept on this Mac** in Privacy & Security clears the mail of accounts that are off too. Whether an account is off stays on this device: a settings backup carries the account, but importing it turns nothing off or on.

With two or more accounts the sidebar adds **All inboxes**: every account's inbox merged, newest first, loading further as you scroll. Every account is checked for new mail and notifies, snoozes and scheduled sends run for all of them, and the Dock badge counts them all. In All inboxes, actions and replies go to the message's own account; labels stay per account.

To keep work and personal mail apart, group your accounts into Spaces: the sidebar, All inboxes, search and the From list then show only the accounts of the Space that is open, while every account keeps getting its mail. An account's page in **Settings › Accounts** picks its Space. See [Spaces](guide.md#spaces).

## Set up a phone or computer

Mirador on an iPhone, iPad or Android device can take the accounts from this computer instead of having each one typed in, and so can [another computer](#another-computer). Both have to be on the same network.

1. Here, open **Settings › Accounts** and choose **Show code…** under **Set up a phone or computer**. A code works for two minutes and for one device; **New code** makes another.
2. On the phone, choose **Scan code from computer** on the welcome screen or in Add account, and point the camera at the code.
3. Both screens then show the same six-digit number. Check that they match, switch off any account or calendar that should stay here, and choose **Send**. If the numbers differ, or nobody is scanning, choose **Don't send**.

What the phone has already is marked **Already on this device** and does not go again: scanning a code on a phone that is in use only adds what you switch on, and leaves its preferences and its other accounts as they are.

What goes along: the accounts with their passwords and sign-ins, their signatures and filters, Mirador's preferences, and the calendar accounts and calendars by link, with their names and colors. Microsoft calendars come with their mail account. Calendars kept only on this computer stay here.

Google is the exception, because a sign-in on Google's page belongs to the app it was made in:

- **A Google mail account that signed in on Google's page** is added on the phone and marked **Sign in**. It asks for Google's page there, or for an app password where the phone's Mirador has no Google sign-in. A Gmail account that already uses an app password comes over signed in.
- **Google calendars** that signed in on Google's page ask for it again too; those with an app password come signed in. Where the phone's Mirador has no Google sign-in, the first kind is not added, and the dialog and the phone say so: add them there by their secret address in iCal format.

### Another computer

A computer needs no camera: under the QR code is the same offer as a short code of 16 letters and digits, such as `K7F4 9QXM 2RTB 6HWD`. It works between Mac, Windows and Linux.

1. On the new computer, choose **From another computer or phone** on the welcome screen or in **Add account**.
2. Type the code, or copy it here and paste it there. Capitals and spaces don't matter.
3. Both screens then show the same six-digit number. Compare them, as with a phone, and choose **Send** here.

A computer without accounts gets everything a [backup](guide.md) of the settings has: the accounts with their passwords and sign-ins, signatures and filters, the calendars, and Mirador's preferences, shortcuts and look. A computer in use only adds the accounts it does not have, and keeps its own preferences. What still needs a sign-in is listed at the end; for Google that is the same as on a phone.

On a Mac, the new computer asks for **Local Network** the first time (**System Settings › Privacy & Security › Local Network**). On Windows, the firewall may ask on the computer that shows the code. A code to type is only there while this computer has an address on a local network.

### From your phone

If your accounts are on your phone, it can set up a computer. Both have to be on the same network.

1. On the computer, choose **From another computer or phone**, then **Show a code to scan**. A code works for two minutes and for one phone.
2. On the phone, open **Settings**, choose **Set up a computer** and point the camera at the code.
3. Both screens then show the same six-digit number. Compare them, switch off what should not go along, and choose **Send** on the phone. If the numbers differ, don't send.

The computer gets what a phone has: the accounts with their passwords and sign-ins, signatures and filters, and the calendars. A computer in use only adds the accounts it does not have. The two are not paired: an account you add on the phone later does not go to the computer by itself.

Here the phone connects to the computer, so a firewall on the computer has to let Mirador take connections, and Windows may ask the first time. A virtual machine that shares its host's address can't be reached by a phone: use the code from another computer there.

### Accounts you add later

A phone that scanned a code stays paired with this computer. When you add an account or a calendar here, Mirador asks which of your phones should have it too. It goes to those you leave switched on the next time you open Mirador there, on the same network as this computer, with Mirador open here. Nothing goes to a phone you did not switch on, and **Not now** leaves them all out.

A computer set up from here is paired in the same way, and gets the account within a minute while Mirador is open on both. It lists this one under **Settings › Accounts › Set up from**, where **Remove** ends the pairing from its side.

**Settings › Accounts › Paired devices** lists them, with how many of your accounts each has and what is still on its way. **Accounts…** has a switch for everything a phone does not have, so you can send it later, or change your mind before it went. An account that is on a phone is removed there, not here. **Remove** ends the pairing: the phone keeps what it has and gets nothing more. Remove a phone you lost or gave away, and change the passwords of the accounts that were on it.

A phone set up before Mirador kept phones paired needs one more scan. If it has all your accounts already, the dialog offers **Pair**.

If the phone says the computer did not answer, check that both are on the same network, that the network lets its devices reach each other (guest Wi-Fi often does not), and that a firewall on this computer allows Mirador to take connections. On an iPhone or iPad, Mirador also needs **Local Network** in the Settings app.
