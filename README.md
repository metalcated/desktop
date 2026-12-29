<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/icon-dark.png" />
    <img src=".github/assets/icon-light.png" alt="Mirador" width="128" height="128" />
  </picture>

  <h1>Mirador</h1>

  <p>
    <strong>English</strong> ·
    <a href="docs/readme/README.es.md">Español</a> ·
    <a href="docs/readme/README.de.md">Deutsch</a> ·
    <a href="docs/readme/README.fr.md">Français</a> ·
    <a href="docs/readme/README.pt-BR.md">Português (Brasil)</a> ·
    <a href="docs/readme/README.ru.md">Русский</a> ·
    <a href="docs/readme/README.ja.md">日本語</a> ·
    <a href="docs/readme/README.zh-Hans.md">简体中文</a> ·
    <a href="docs/readme/README.md">More</a>
  </p>

  <p><strong>Blazing fast mail. No bloat.</strong></p>

  <p>
    A native email client for macOS, Windows and Linux, written in Rust and drawn on the GPU with <a href="https://www.gpui.rs">GPUI</a>.<br />
    Every action is one key, your mail stays on your computer, and there is nothing in it you didn’t ask for.
  </p>

  <p>
    <img src="https://img.shields.io/badge/macOS-12%2B-black?style=flat&logo=apple" alt="macOS 12 or newer" />
    <img src="https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4?style=flat" alt="Windows 10 and 11" />
    <img src="https://img.shields.io/badge/Linux-Ubuntu%2024.04%2B-e95420?style=flat&logo=linux&logoColor=white" alt="Linux: Ubuntu 24.04 or newer" />
    <img src="https://img.shields.io/badge/Rust-2024-b7410e?style=flat&logo=rust" alt="Rust" />
    <img src="https://img.shields.io/badge/UI-GPUI-8b7cff?style=flat" alt="GPUI" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-3da639?style=flat" alt="GPL-3.0 license" /></a>
    <a href="https://github.com/metalcated/mirador-desktop"><img src="https://img.shields.io/badge/chat-Discord-5865F2?style=flat&logo=discord&logoColor=white" alt="Discord" /></a>
  </p>

  <p>
    <a href="https://github.com/metalcated/mirador-desktop"><strong>github.com/metalcated/mirador-desktop</strong></a> ·
    <a href="#features">Features</a> ·
    <a href="#install">Install</a> ·
    <a href="#keys">Keys</a> ·
    <a href="#privacy">Privacy</a> ·
    <a href="docs/guide.md">Guide</a> ·
    <a href="CONTRIBUTING.md">Contributing</a> ·
    <a href="https://github.com/metalcated/mirador-desktop">Discord</a>
  </p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/showcase-dark.png" />
    <img src=".github/assets/showcase-light.png" alt="Mirador's window: the sidebar with the split inbox, mailboxes and labels, the thread list, and an open email." width="100%" />
  </picture>
</p>

## Features

- **Fast by nature.** Native Rust on the GPU, no Electron.
- **One key for everything.** `E` done, `H` snooze, `R` reply, `⌘K` any action.
- **Every account, one inbox.** Gmail, Microsoft, IMAP and JMAP, one search.
- **[Spaces](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md).** Work, Personal and more, each with its own inbox.
- **Inbox categories.** People, Notifications and Newsletters, or Important and Other, each with a count, per account.
- **Snooze, reminders,** undo send and send later.
- **Private.** Your mail stays on your computer, encrypted, offline too.
- **[AI writing help](https://github.com/metalcated/mirador-desktop/blob/main/docs/ai.md).** With the model you choose, off until you want it.
- **[Assistants](https://github.com/metalcated/mirador-desktop/blob/main/docs/assistants.md).** Claude, Cursor or any MCP app, in the accounts you allow.
- **Light and dark [themes](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md),** plus [community ones](https://themes.nimbra.me/).
- **Speaks your language,** following your system's.
- **[Accessible to everyone](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md).** Screen readers and the keyboard, everywhere.

[Everything it does](docs/guide.md#features)

## Themes

Ten color sets, each in light and dark, and the list laid out your way: beside the reading pane or across the window, at three densities. All in Settings › Appearance. [Try them all on github.com/metalcated/mirador-desktopthemes](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md).

### Layouts

<table>
  <tr>
    <th>Right of list</th>
    <th>No split</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/nimbra-dark.webp" />
        <img src="https://nimbra.me/readme/themes/nimbra-light.webp" alt="The list beside the reading pane, at the Default density." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/layout-no-split-dark.webp" />
        <img src="https://nimbra.me/readme/themes/layout-no-split-light.webp" alt="The list across the whole window, one line a row (Comfortable)." width="100%" />
      </picture>
    </td>
  </tr>
</table>

### Colors

<table>
  <tr>
    <th>Mirador</th>
    <th>Mono</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/nimbra-dark.webp" />
        <img src="https://nimbra.me/readme/themes/nimbra-light.webp" alt="Mirador in the Mirador colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/mono-dark.webp" />
        <img src="https://nimbra.me/readme/themes/mono-light.webp" alt="Mirador in the Mono colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>One</th>
    <th>Nord</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/one-dark.webp" />
        <img src="https://nimbra.me/readme/themes/one-light.webp" alt="Mirador in the One colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/nord-dark.webp" />
        <img src="https://nimbra.me/readme/themes/nord-light.webp" alt="Mirador in the Nord colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>JetBrains</th>
    <th>Meridian</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/jetbrains-dark.webp" />
        <img src="https://nimbra.me/readme/themes/jetbrains-light.webp" alt="Mirador in the JetBrains colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/meridian-dark.webp" />
        <img src="https://nimbra.me/readme/themes/meridian-light.webp" alt="Mirador in the Meridian colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>Catppuccin</th>
    <th>Tokyo Night</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/catppuccin-dark.webp" />
        <img src="https://nimbra.me/readme/themes/catppuccin-light.webp" alt="Mirador in the Catppuccin colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/tokyonight-dark.webp" />
        <img src="https://nimbra.me/readme/themes/tokyonight-light.webp" alt="Mirador in the Tokyo Night colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>Gruvbox</th>
    <th>Rosé Pine</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/gruvbox-dark.webp" />
        <img src="https://nimbra.me/readme/themes/gruvbox-light.webp" alt="Mirador in the Gruvbox colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/rosepine-dark.webp" />
        <img src="https://nimbra.me/readme/themes/rosepine-light.webp" alt="Mirador in the Rosé Pine colors: the sidebar, the list and an open newsletter." width="100%" />
      </picture>
    </td>
  </tr>
</table>

Looking for more? [Browse the community themes](https://themes.nimbra.me/), or share your own.

## Accounts

| Account | How Mirador connects |
| --- | --- |
| Gmail, Google Workspace | IMAP and SMTP with an [app password](https://github.com/metalcated/mirador-desktop/blob/main/docs/app-passwords.md#gmail) while Google reviews Mirador; accounts that signed in with Google before keep the Gmail API |
| Outlook.com, Hotmail, Microsoft 365 | IMAP and SMTP, signed in with Microsoft (OAuth, XOAUTH2) |
| Fastmail, Stalwart, any JMAP server | JMAP, with an API token or the password |
| iCloud, Yahoo, Zoho, any other | IMAP and SMTP, with the password or an app password |

New mail arrives at once where the server supports it (IMAP IDLE, JMAP push), and only what changed is fetched (CONDSTORE). Passwords and sign-ins stay in your system's keychain. Not supported yet: POP3, and Exchange servers over EWS or ActiveSync. [Connecting your mail](docs/accounts.md) has the details.

## Install

- **Mac** (macOS 12+): [`Mirador.dmg`](https://github.com/metalcated/mirador-desktop/releases), or `brew install --cask nimbra-mail/tap/nimbra`
- **Windows** (10 and 11): [`Mirador-Setup.exe`](https://github.com/metalcated/mirador-desktop/releases/latest). Windows may warn about an unknown publisher: choose **More info**, then **Run anyway**.
- **Linux** (Ubuntu 24.04+, Debian; x86_64 and arm64): `sudo apt install ./mirador_<version>_<arch>.deb`
- **Fedora 40+, openSUSE Tumbleweed:** `sudo dnf install ./mirador-<version>-1.<arch>.rpm` (`zypper install` on openSUSE)
- **Arch, Manjaro, EndeavourOS, Arch Linux ARM:** add Mirador's repository once, as [github.com/metalcated/mirador-desktop/releases](https://github.com/metalcated/mirador-desktop/releases) shows, then `sudo pacman -Syu mirador-bin`. Or download the release's `PKGBUILD`, then `makepkg -si`.
- **Any distribution, nothing to install:** the release's AppImage (`mirador-<version>-linux-<arch>.AppImage`, WPE WebKit inside): `chmod +x` it and run it. Needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 and later).
- **Or** the release's tarball, then `./install.sh` (into `~/.local`, no root).

Mirador updates itself on the Mac and Windows, and with the system's updates on Linux: the .deb and the .rpm add Mirador's repository (apt, dnf, zypper), on Arch `pacman -Syu` brings new versions, and the AppImage and the tarball's Mirador update themselves. Every Linux package and repository is signed with the key `DFD9 A1F5 CE28 3D88 4C38 6096 E9C5 9CB2 22B3 28D5`. It is in alpha: expect rough edges. [Connecting your mail](docs/accounts.md) covers Gmail, Microsoft, IMAP and JMAP, [CHANGELOG.md](CHANGELOG.md) has what's new, and [Developing Mirador](docs/development.md) has how to build it yourself.

## Keys

| Key | Action |
| --- | --- |
| `J` / `K` | Next / previous thread |
| `E` | Mark done |
| `H` | Snooze |
| `R` / `C` | Reply / new message |
| `/` | Search |
| `⌘K` | Any action, by typing |
| `?` | Every shortcut |

Every key can be changed in **Settings › Shortcuts**. The full list is in [docs/keys.md](docs/keys.md).

## Privacy

- **No Mirador server.** Mirador talks straight to your mail servers.
- **Encrypted at rest,** with sign-ins and the key in the Keychain (Credential Manager on Windows, the login keyring on Linux).
- **Locked-down email:** no scripts, nothing remote but images, and in the reader, images only when you ask.
- **Assistants only when you say so.** Off by default and local only; mail an assistant reads goes to its provider.
- **Anonymous usage counts only:** how many computers open Mirador each day, with the app and system version. Nothing about you or your mail. Turn it off in **Settings › Privacy & Security**; [`src/usage.rs`](src/usage.rs) is all of the code.

[Privacy and security](docs/privacy.md) has every detail, the telemetry event included.

## Documentation

- [Using Mirador](docs/guide.md): reading, organising, snooze, blocking, writing
- [Keyboard shortcuts](docs/keys.md)
- [Connecting your mail](docs/accounts.md)
- [Privacy and security](docs/privacy.md)
- [Assistants (MCP)](docs/assistants.md)
- [Developing Mirador](docs/development.md) and [testing](docs/testing.md)

## Contributing

Bug fixes are welcome; for anything bigger, start a discussion first. [CONTRIBUTING.md](CONTRIBUTING.md) has how to run it and what a good change looks like, and [Translations](CONTRIBUTING.md#translations) how to help translate. Found a security problem? Report it privately: see [SECURITY.md](SECURITY.md). Questions or ideas? Talk to us on [Discord](https://github.com/metalcated/mirador-desktop).

## License

Mirador is free software, licensed under the GNU General Public License v3.0 or later ([LICENSE](LICENSE)), with an additional permission for app stores ([APP_STORE_EXCEPTION.md](APP_STORE_EXCEPTION.md)): anyone may ship Mirador or a fork through the App Store, Google Play or the Microsoft Store, as long as its source stays available under the same license. Versions released before this change were MIT ([docs/license-history/MIT-LICENSE.txt](docs/license-history/MIT-LICENSE.txt)).
