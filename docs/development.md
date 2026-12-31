# Developing Mirador

How to build and run Mirador, open any screen directly, work on the engine beside it, and where the code lives. [CONTRIBUTING.md](../CONTRIBUTING.md) has what a good change looks like, and [testing.md](testing.md) how it is tested.

- [Building](#building)
- [Screenshot states](#screenshot-states)
- [Looking at the printed page](#looking-at-the-printed-page)
- [Working on the engine](#working-on-the-engine)
- [Layout](#layout)
- [Sidebar glass](#sidebar-glass)
- [App icon](#app-icon)
- [Desktop widgets](#desktop-widgets)
- [Live tests](#live-tests)
- [Releases](#releases)

## Building

```sh
scripts/gpui-patch.sh sync
cargo run
```

Mirador builds GPUI 0.3.0 with a patch (`patches/gpui.patch`: what GPUI does not do yet and Mirador needs, listed at its top). It needs Rust 1.100 or newer. Cargo takes the patched crates from `third_party/gpui/<crate>`, which is not in the repo: `scripts/gpui-patch.sh sync` downloads the published crates, checks their checksums and applies the patch. Run it once after cloning and again when the patch changes; it does nothing when the folder is current, and `run-dev.sh`, `bundle-macos.sh` and CI run it for you. To change the patch, edit `third_party/gpui` and run `scripts/gpui-patch.sh write`; `check` confirms the folder is exactly the crates plus the patch.

Mirador's mail engine is its own repo, [mirador-core](https://github.com/metalcated/mirador-core); Cargo fetches it from GitHub at the commit named in `Cargo.toml`. To change the engine and the app together, see [Working on the engine](#working-on-the-engine).

Without an account set up, or with `MIRADOR_DEMO=1`, Mirador runs on built-in sample data and never touches the network. To use a real account in a build of your own, see [Connecting your mail](accounts.md#gmail).

To build the Mac app:

```sh
./scripts/bundle-macos.sh
open target/bundle/Mirador.app
```

This builds the release binary and wraps it in `Mirador.app` with the app icon. It needs Xcode 26 or newer. The script signs the app with your Developer ID or Apple Development certificate if one is in the keychain (override with `MIRADOR_SIGN_IDENTITY`). Signing matters for day-to-day use: macOS ties Keychain permission to the app's signature, so an unsigned build asks for the Keychain after every rebuild. For development, `./scripts/run-dev.sh` builds, signs and runs the debug binary the same way.

GPUI is built with the `runtime_shaders` feature, so Xcode's Metal toolchain is not required.

Apple Contacts works only from the bundled, signed `Mirador.app`: macOS asks for Contacts only on behalf of an app whose Info.plist has `NSContactsUsageDescription`, and the hardened runtime needs the `com.apple.security.personal-information.addressbook` entitlement (`scripts/entitlements.plist`, applied by `scripts/sign-macos.sh`). A bare `cargo run` binary has neither, so Settings shows Apple Contacts as not available on this Mac, as it does on Linux.

New-mail notifications show the sender's picture in place of the app's icon, as in Messages, only in a build signed with the Communication Notifications entitlement. That entitlement comes from a provisioning profile: in the Apple Developer portal, turn on Communication Notifications for the `dev.metalcated.mirador` App ID, make a Developer ID provisioning profile for it, and point `MIRADOR_PROVISIONING_PROFILE` at the downloaded `.provisionprofile` when running `scripts/bundle-macos.sh` (or `scripts/sign-macos.sh`). The script embeds it and adds the entitlement. Without it the picture shows beside the notification's text instead.

## Screenshot states

`MIRADOR_SCREEN=welcome`, `palette` (the command palette), `palette-move` (Move to), `finder` (the search panel, holding `MIRADOR_SEARCH` if set), `zero`, `loading`, `calendar` (the calendar on sample events; `calendar-day`, `calendar-week`, `calendar-month` and `calendar-agenda` for a view, `calendar-event` with an event's card, `calendar-edit` and `calendar-new` with the editor, `calendar-add` with Add a calendar, `calendar-google` with its form for a Google account), `compose`, `compose-suggest`, `compose-account` (a new message with the Add account sheet over it), `send-later` (a new message with Send later's menu open) and `send-later-date` (its calendar), `scheduled-toast` (the notice Send later shows, with its View), `draft`, `bulk` (three threads picked), `quick-actions` (the toolbar's quick actions menu; `quick-actions-bulk` with three threads picked), `quick-actions` (the toolbar's quick actions menu; `quick-actions-bulk` with three threads picked), `window`, `more`, `offline`, `snooze`, `snooze-time`, `shortcuts`, `account` (and `account-servers`), `update`, `update-download`, `updated`, `up-to-date`, `settings`, `settings-accounts` (and `settings-accounts-picture`, where the first account shows as having a chosen picture, for its ×), `settings-remove`, `settings-phone` (Settings › Accounts with the code a phone scans; `settings-phone-ask` with a phone waiting for a yes, `settings-phone-sent` once it has everything, `settings-phone-devices` with the paired phones, `settings-phone-device` with the accounts of one), `computer-code` (Add account on the page that takes a code from another computer; `computer-number` with the number both show, `computer-done` with what is left to do, `computer-phone` with the code a phone scans to hand its accounts over, `computer-phone-number` with the number it shows), `phone-new` (an account just added, offered for the paired phones), `settings-appearance`, `settings-reading`, `settings-composing` (also `settings-composing-html` and `settings-composing-preview`, on the sample's HTML signature, `settings-composing-design`, with the signature designer open on it, and `settings-composing-ai`, with writing help's chat open on the signature when writing help is on), `settings-notifications`, `settings-privacy` (`MIRADOR_APPLE_CONTACTS=off`, `waiting`, `authorized`, `reading`, `denied`, `denied-off`, `failed` or `restricted` picks the Apple Contacts row's state), `settings-assistants` (Settings › Assistants MCP on sample answers, nothing read; `settings-assistants-files` with Any file chosen, and its warning), `delete-label` (a label two accounts have, asking which to delete it from), `edit-label` (the label sheet editing a label, with a color picked), `settings-shortcuts` (also `settings-shortcuts-record`, `settings-shortcuts-replace`, `settings-shortcuts-search` and `settings-shortcuts-reset`), `settings-quick-actions` (Settings › Shortcuts with a few quick actions; `settings-quick-actions-edit` with the page of one), `settings-quick-actions` (Settings › Shortcuts with a few quick actions; `settings-quick-actions-edit` with the page of one), `settings-about` or `about`, `settings-diagnostics` (Settings › Diagnostics on a sample report, with an account in each state: all kept, downloading, paused after an error, changes waiting, not started, the log shown; `settings-diagnostics-accounts` with the accounts shown too) opens that screen directly on the sample data. `MIRADOR_SHORTCUTS_TAB=<n>` switches the shortcuts sheet to tab n a second after it opens. `MIRADOR_THEME=light` starts in light mode. `MIRADOR_SCROLLBARS=1` starts with scroll bars shown. `MIRADOR_SIDEBAR_OPACITY=40` starts with the sidebar at that opacity, in percent (100 is solid). `MIRADOR_SIDEBAR=closed` (or `open`) starts with the sidebar hidden or docked, and `MIRADOR_LIST=closed` with the list hidden. `MIRADOR_LIST_WIDTH=<px>` sets the list's width. `MIRADOR_MAILBOX=sent` (or `starred`, `snoozed`, `scheduled`, `drafts`, `done`, `all`, `important`, `spam`, `trash`, or a Split Inbox tab: `primary`, `updates`, `promotions`, `social`) opens that mailbox first. `MIRADOR_OPEN=<row>` opens that thread first. `MIRADOR_READER=1` starts in the native reader view. `MIRADOR_SEARCH=<query>` starts with a search run. `MIRADOR_SHIFT=<px>` moves the window sideways. `MIRADOR_NOTIFY_TEST=1` posts one sample notification, to check the setup. `MIRADOR_PICTURES=<folder>` gives the sample senders profile pictures from `<folder>/<source>/<address>.png` (`apple`, `business`, `gravatar`, `website` or `google`), following the sources in Settings; sample data never asks the network for pictures.

## Looking at the printed page

The printed page (`src/print.rs`) can be looked at without printing: `MIRADOR_PRINT_OUT=<folder> cargo test print_sample -- --ignored` writes the sample thread as a conversation (in its reader text and in its own formatting) and as one message, as HTML files to open in Safari.

## Working on the engine

To build the app against your own copy of [mirador-core](https://github.com/metalcated/mirador-core) instead, clone it next to this repo and switch to it:

```sh
git clone https://github.com/metalcated/mirador-core ../core
scripts/local-core.sh on      # build mirador-core from ../core
scripts/local-core.sh status  # which one is in use
scripts/local-core.sh off     # back to the commit in Cargo.toml
```

`on` writes a gitignored `.cargo/config.toml` with a `[patch]` for the git dependency; `Cargo.toml` stays as it is. While it is on, `Cargo.lock` points mirador-core at the local path: run `off` before committing (CI rejects a `Cargo.lock` without the GitHub source). To take up a change to the engine, merge it there, change every mirador-core `rev` in `Cargo.toml` to the merged commit, and run `cargo update -p mirador-core -p imap-proto`.

Mirador started as a copy of Nimbra, and still takes up its releases: [Releases of Nimbra](upstream.md) has how.

## Layout

The mail engine (providers, MIME, discovery, the encrypted store, sending, contacts, signatures, snooze) is not in
this repo: it is [mirador-core](https://github.com/metalcated/mirador-core), which the iOS app runs too. Cargo takes it from
GitHub at the commit in `Cargo.toml` (or from `../core`, with [`scripts/local-core.sh on`](#working-on-the-engine)); `crate::mail`, `crate::gmail` and the rest are its
modules, brought in by name in `src/main.rs`. Changes to how mail is fetched, kept or sent go there.

**The Mac app** (`src/`, GPUI):

- `src/theme.rs`: colours for dark and light (flat ones: no gradients, but for the fades where something scrolls out of sight), fonts
- `src/theme_json.rs`: a theme as JSON, copied and pasted in Settings › Appearance
- `src/os.rs`: the system and its version, for Settings › Diagnostics, the log and Help's bug report
- `src/update.rs`: the app's own updates (the feed, the download and its checks)
- `src/checking.rs`, `src/arrival.rs`, `src/quitting.rs`: checks for mail, Inbox Zero at launch, and what quitting has to finish
- `src/signature_images.rs`: signature images drawn natively, from the core's downloaded copies
- `src/pictures.rs`: sender pictures in place of initials, from the sources in Settings › Appearance (`mirador_core::avatars`)
- `src/webview/`, `src/mail_views.rs`: the locked-down web view (shared rules in `mod.rs`, one file per platform), and the emails in their own formatting inside a conversation
- `src/editor.rs`, `src/editor.html`: the formatted message editor, a system web view running Mirador's own page
- `src/app.rs`: the app's state, key actions and the window's layout; the rest of the `Mirador` type continues in `accounts.rs`, `mailbox.rs`, `threads.rs`, `labels.rs`, `finder.rs`, `composer.rs`, `outgoing.rs` and `menus.rs`
- `src/rail.rs`: the slim sidebar, left of the sidebar
- `src/sidebar.rs`, `src/list.rs`, `src/reading.rs`, `src/snooze_menu.rs`, `src/palette.rs`: the sidebar, the thread list (with Inbox Zero), the reading pane, the Snooze menu and the command palette
- `src/snooze_parse.rs`: the times typed in the Snooze menu's field (`7d`, `16:30`, `mon 4pm`), read into a moment
- `src/list_look.rs`, `src/when.rs`: the list's layout from Settings › Appearance (Reading pane, Density, Between messages, Preview on two lines, Make unread mail stand out and Account colors, kept in `list.json`), and the date groups and row times
- `src/integration.rs`, `src/system_events.rs`, `src/notify.rs`, `src/system.rs`: what macOS tells the app (links, notification answers, wake, network, appearance, display options) and what the app does with it; notifications, the Dock badge and opening at login
- `src/widgets.rs`, `src/widget_content.rs`, `macos/Widgets/`: the Mac's desktop widgets (see [Desktop widgets](#desktop-widgets))
- `src/settings_window.rs`, `src/message_window.rs`, `src/add_account.rs`: the Settings window, a conversation in a window of its own, and the sheet that adds an IMAP account
- `src/window_frame.rs`, `src/place.rs`: the main window's frame, and the account and mailbox it shows, across launches
- `crates/mirador-signature/`, `src/settings_signature_design.rs`, `src/signature_designs.rs`: the signature designer: what makes the HTML and cuts the pictures (no UI in it), its page in Settings › Composing, and the designs kept in `signature-designs.json`, by signature
- `src/wallpaper_windows.rs`, `src/erase.rs`: what shows through the sidebar (see [Sidebar glass](#sidebar-glass))
- `src/ui.rs`, `src/input.rs`: shared building blocks and the text field
- `src/i18n.rs`, `locales/`: the languages Mirador speaks: every word the app shows is a Fluent message in `locales/<id>/` (English in `en-US`), drawn with `t!("key")`; `build.rs` builds the files in (see [Translations](../CONTRIBUTING.md#translations))
- `assets/`: the app icon, bundled Geist fonts (with italics) and the heading font (OFL; "Connect your inbox", "Add another inbox" and Inbox zero's Classic look), cut from Geologica by `scripts/heading-font/cut.py` with the wordmark drawn in it, and Lucide-style icons

Code that differs between macOS, Windows and other systems sits behind one module per capability; see [Platforms](platforms.md).

## Sidebar glass

The sidebar, and the slim one left of it, are see-through: the theme's colour at **Settings › Appearance › Sidebar opacity** (`theme::sidebar_alpha`) over whatever is behind the window, which shows as it is. Nothing is blurred, tinted or drawn under it. Nimbra's look, the desktop picture blurred in a layer of its own (`src/wallpaper.rs`), tinted the sidebar in bands of every colour the picture has; that file is kept unused, so that Nimbra's releases still merge. On a Mac the main window is always see-through (`ui::main_window_background`) and the panes draw their own solid colour. On Linux it is while the sidebar is, on Wayland where the desktop can blur what is behind windows, though no blur is asked for; elsewhere the sidebar is solid. With **Sidebar transparency** off, or the opacity at 100%, it is solid on every system (`display_prefs::opaque_sidebar` decides for all of them). On Windows the window can't be see-through (`GPUI_DISABLE_DIRECT_COMPOSITION`, for WebView2), so `src/wallpaper_windows.rs` stands in for it: each monitor's desktop picture, blurred once, small and without its colours, laid over the sidebar's colour where the picture is on screen, as faintly as the opacity leaves, and drawn again as the window moves.

## App icon

The icon source is `assets/AppIcon.icon`, an Icon Composer document (layers plus `icon.json`); the same file works for iOS. It is a closed envelope on violet, drawn as SVG in `assets/app-icon-source`: `envelope.svg` and `envelope-dark.svg` are the art, `envelope-mark.svg` the plain shape. The layer is a full 1024×1024 picture with its colours and its shading in it, so it is not glass: Icon Composer only gives the icon its background, and the system's shape, edge and shadow.

`icon.json` gives it all of macOS's appearances. Default is a white envelope on bright violet and Dark a lavender one on deep violet: a layer that differs in Dark has a `-dark` twin (`envelope-dark.png`) shown only there. Clear and Tinted show only the mark: the envelope with its seam cut out, in white.

To change it, draw `envelope.svg` and `envelope-dark.svg` as 1024 px PNGs with their transparency (a browser does, with their shadows) into `assets/AppIcon.icon/Assets`, then run `scripts/app-icons.py`. It draws the alternates again too (below). To take the layers from an export instead, put `envelope.png` in `default-light/` and `default-dark/` and run `scripts/app-icons.py --import <folder>`. It writes `icon.json` and renders the default's pictures again: the Dock's (below), Settings › About's `assets/app-icon.png` and `app-icon-dark.png` (192 px), `assets/windows/mirador.ico` and the listings' `.github/assets/app-icon-512.png`. It needs Xcode's Icon Composer, ImageMagick and librsvg. Then run `scripts/linux-icons.sh` for Linux.

Render a preview from the command line (`--rendition` takes `Default`, `Dark`, `ClearLight`, `ClearDark`, `TintedLight` or `TintedDark`):

```sh
"/Applications/Xcode.app/Contents/Applications/Icon Composer.app/Contents/Executables/ictool" \
  assets/AppIcon.icon --export-image --output-file icon.png \
  --platform macOS --rendition Default --width 512 --height 512 --scale 1
```

The search panel, the Linux tray and the sidebar's Settings row use flat icons, without the system's glass, which is noise that small: `assets/app-icon-36.png` and `app-icon-56.png` (and `-dark`), drawn at their size from `assets/app-icon-source/flat-36.svg` and `flat-56.svg` (and `-dark`), with a bigger envelope, a thicker seam and no folds, so they read that small. The Mac's menu bar icon, `assets/tray-macos.png` (48 by 36 px), is `menu-bar.svg` there. The README shows `.github/assets/icon-light.png` and `icon-dark.png`, the icon at 256 px.

### Alternate icons

Settings › Appearance › App Icon offers thirteen alternates beside the default and its two fixed looks (`src/app_icon.rs`). Each is one flat drawing, `assets/app-icon-source/alternates/<key>.svg`: a full 1024 px square in solid colours, with no gradient, shadow or see-through part (a test holds them to it), and no words. `scripts/app-icons.py --alternates` cuts them to the icon's shape and renders `assets/app-icons/<key>.png` (512 px, the icon 412 px in the middle, the Dock's margin around it); it needs only librsvg's `rsvg-convert`, on any system. To add one, draw its SVG, add its key to `CHOICES`, name it `settings-app-icon-<key>` in `locales/en-US/settings.ftl` and run the script.

The phones offer the same icons. `scripts/app-icons.py --ios <checkout>` and `--android <checkout>` write them there from the same drawings: an icon set each for iOS (which needs ImageMagick too; an Icon Composer document each would make the app 60 MB larger), an adaptive icon each for Android. Where a phone colours icons by itself (tinted, clear or themed), it gets the shape alone, `assets/app-icon-source/marks/<shape>.svg` or `envelope-mark.svg`. Android shows a drawing past its edges as an icon moves, so one that reaches an edge goes on beyond it. A new icon also needs its name in each app's `AppIcon`, in iOS's `project.yml` and in Android's manifest; their tests say what is missing.

They replaced Mirador's own fourteen (the eclipse on a chevron). A Mac that still has one of those picked goes back to Automatic at the next launch. A picked icon is set as the Dock icon while the app runs. While it is closed, the Dock tile plug-in (`macos/DockTile`, built into `Contents/PlugIns` by `scripts/bundle-macos.sh` and signed before the app) shows it: it reads the choice from the app's preferences (`DockIcon`) and the picture from `Contents/Resources/AppIcons`, and the app tells it of a change with a distributed notification. Finder still shows the bundle's own icon. A Dock that ran before the plug-in was installed may need `killall Dock` to load it.

## Desktop widgets

The widgets (`macos/Widgets`, Swift) are a program of their own inside the app, `Contents/PlugIns/MiradorWidgets.appex`, that macOS starts when it wants one drawn. `scripts/widgets-macos.sh` builds it, called by `scripts/bundle-macos.sh`, and `scripts/sign-macos.sh` signs it with its own entitlements: macOS runs a widget only in a sandbox, and this one can reach nothing but one socket in Mirador's data folder, `widget.sock`. It asks there what to show, and the running app answers (`src/widgets.rs`) with what `src/widget_content.rs` works out. Nothing is worked out until a widget has asked. When what a widget shows changes, the app asks macOS to draw it again, through a small Swift library in `Contents/Frameworks`, as Apple offers that to Swift alone; once the last one is taken off the desktop, it stops working it out. As it opens, the app ends the widgets' program if it is running: it outlives an update, and macOS refuses what the old one draws.

`cargo run` has no widgets and answers none, and macOS runs none from an app left unsigned: without a certificate, bundle it with `MIRADOR_SIGN_IDENTITY=-`. Only a build signed by Mirador's team can tell its own widgets from another program: any other answers whatever program of yours asks. With sample mail the app does not answer them, so that it never shows in the widgets of the Mirador you use; `MIRADOR_WIDGETS=1` has it answer, for a copy with a home folder of its own. `/System/Library/CoreServices/WidgetKit Simulator.app` shows a widget at each size without placing it.

## Live tests

The IMAP and SMTP code, in [mirador-core](https://github.com/metalcated/mirador-core), has live tests against local Dovecot and Mailpit servers (OrbStack or Docker); its `docs/testing.md` has the setup.

## Releases

`./scripts/release <version>` builds, signs, notarizes and publishes a release; see [releasing.md](releasing.md). What changed in each version is in [CHANGELOG.md](../CHANGELOG.md).
