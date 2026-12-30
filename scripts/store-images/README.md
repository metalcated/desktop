# Store and promo pictures

Draws every picture the App Store, Google Play, the Microsoft Store and GitHub take, from one design: the app's envelope in flat colours, with real screens of the app on made-up mail.

```sh
STORE_SHOTS=<folder of screens> node scripts/store-images/render.mjs <output folder> [part of a file name]
```

It needs Node and Playwright, nothing else. `STORE_NAME` and `STORE_TAGLINE` change the name and the main line everywhere. The name and the big lines are in the app's own heading font, `*word*` is the slanted word in them, and everything else is in Geist. It stops at a gradient, a shadow or a blur (only the app's own icon is shaded, and goes in as it is), and checks each picture's exact size, weight and that it has no alpha channel.

A screenshot shows light and dark mode at once: the same screen in both, cut on a slant. So every screen is needed twice, `<name>.png` and `<name>-dark.png`, taken at the same size and moment so that the two halves line up. `mode: 'light'` or `'dark'` on a picture in `set.mjs` shows one alone. Where a store wants the bare screen, both versions are in the set.

- `set.mjs`: the list of pictures, their sizes, words and screens.
- `looks.mjs`: how a screenshot, a banner or a dark one is composed. `letter` for screenshots and `ink` are the two looks beside the chosen one.
- `art.mjs`: colours (the app icons'), type, the envelope, the phone, tablet and window.
- `capture/`: how the screens were taken. They are not in the repo.

## Sizes and rules

As the stores' pages gave them on 2026-12-29. Look again before an upload.

| Store | Picture | Size | Rule |
| --- | --- | --- | --- |
| Apple | iPhone, large / medium display | 1320 × 2868 / 1206 × 2622 | up to 10, no alpha |
| Apple | iPad 13″ | 2752 × 2064 | required for iPad |
| Apple | Mac | 2880 × 1800 | required for the Mac |
| Apple | Header, search results, universal | 3840 × 1646, 3840 × 2560, 5244 × 2950 | the art stays in the safe area (`safe` in `set.mjs`); no prices, addresses or other platforms |
| Google | Phone | 1440 × 2560 | 2 to 8, the line under 20% of the picture, no "best" or "new" |
| Google | Tablets | 2560 × 1440 | 16:9, no words added |
| Google | Banner, icon | 1024 × 500, 512 × 512 | no device in the banner |
| Microsoft | Screens | 3840 × 2160 | no logos or words added |
| Microsoft | Poster, box | 1440 × 2160, 2160 × 2160 | the name in the top two thirds |
| Microsoft | Hero, tile | 3840 × 2160, 300 × 300 | no words in the hero |

[Apple screenshots](https://developer.apple.com/help/app-store-connect/reference/app-information/screenshot-specifications) · [Apple artwork](https://developer.apple.com/help/app-store-connect/reference/app-information/creative-assets-specifications) · [Google Play](https://support.google.com/googleplay/android-developer/answer/9866151) · [Microsoft Store](https://learn.microsoft.com/en-us/windows/uwp/publish/app-screenshots-and-images)

## Taking the screens

Only ever on the built-in sample mail, never on a real mailbox. The sample names real companies and people, so run `capture/neutral-sample-mail.sh <folder>` on a scratch copy first and never commit what it changes.

- Desktop on Linux: `capture/desktop-linux.sh`, at 1440 × 900 (`desktop-*`) and 1920 × 1080 (`wide-*`): the inbox, `MIRADOR_SCREEN=calendar-week` and `MIRADOR_SCREEN=palette`, each with `MIRADOR_THEME=light` and `dark`.
- Android: `capture/StoreShots.kt`, a Robolectric test for a scratch copy of the android repo (phone 400 × 800 dp, tablets 16:9). A few screens it opens are private in the app, so open them up in the copy.
- iPhone and iPad: `capture/simulator.sh`, on a Mac, with a Debug build made from a scratch copy.
- Mac: `capture/desktop-mac.sh`, on a Mac with a Retina screen, so that the window is the Mac's own. From another screen it is only 1480 pixels wide: `set.mjs` then takes it for GitHub's page alone, and the Linux build stands in for the store.
- Windows: on a real Windows PC, as `windows-inbox`, `windows-calendar` and `windows-palette`.

The names say which system a screen is from: `iphone-`, `ipad-`, `mac-` and `windows-`. Where those aren't there, the Android app (`phone-`, `pad-`) and the Linux build (`desktop-`, `wide-`) stand in for them, which is fine for a draft but not for an upload.
