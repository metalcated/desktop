// The full set in one look (looks.mjs): every picture the stores and GitHub take, at their sizes.
// Sizes and rules as the stores' own pages gave them on 2026-12-29; README.md has the links.
import { NAME, TAGLINE, TONES as T, INK, PAPER, icon, open, layer, phone, tablet, windowed, headline, page, at, screen, own } from './art.mjs';
import { flapped, ink, letter, sheet, wordmark } from './looks.mjs';

/** The phone's pictures, in the order they go up. Each shows light and dark at once; `dark` ones are dark alone. */
const PHONE = [
  { shot: 'phone-inbox', text: TAGLINE, tone: T.violet },
  { shot: 'phone-month', text: 'Mail and calendar, side by side.', tone: T.coral },
  { shot: 'phone-sidebar', text: 'Every account in one place.', tone: T.coast },
  { shot: 'phone-thread', text: 'Every reply, in order.', tone: T.fern },
  { shot: 'phone-filter', text: 'Turn any email into a rule.', tone: T.rose },
  { shot: 'phone-appearance', text: 'Make it look like yours.', tone: T.amber },
  { shot: 'phone-inbox', text: 'Easy on the eyes at night.', dark: true },
];
const PAD = [
  { shot: 'pad-inbox', text: TAGLINE, tone: T.violet },
  { shot: 'pad-month', text: 'Mail and calendar, side by side.', tone: T.coral },
  { shot: 'pad-inbox', text: 'Easy on the eyes at night.', dark: true },
];
const DESK = [
  { shot: 'desktop-inbox', text: TAGLINE, tone: T.violet },
  { shot: 'desktop-calendar', text: 'Mail and calendar, side by side.', tone: T.coral },
  { shot: 'desktop-palette', text: 'Everything is one key away.', tone: T.fern },
  { shot: 'desktop-inbox', text: 'Easy on the eyes at night.', dark: true },
];
/** The same pictures with the screens of the system they are for, where those have been taken. */
const on = (kind, list, least) => list.map((p) => ({ ...p, shot: own(kind, p.shot, least) }));
// The Mac's window from a screen that isn't Retina is sharp enough for GitHub's page (MAC_PAGE), not for the store.
const IPHONE = on('iphone', PHONE), IPAD = on('ipad', PAD), MAC = on('mac', DESK, 2200), MAC_PAGE = on('mac', DESK), WINDOWS = ['inbox', 'calendar', 'palette'].map((n) => own('windows', `wide-${n}`));
const TRIO = ['phone-thread', 'phone-inbox', 'phone-month'].map((shot) => own('iphone', shot));
const slug = (s) => s.toLowerCase().replace(/[^a-z]+/g, '-').replace(/^-|-$/g, '');
const each = (list, dir, w, h, draw) => list.map((p, i) => ({ file: `${dir}/${i + 1}-${slug(p.shot.replace(/^(phone|iphone|pad|ipad|desktop|mac|tablet\d*|wide|windows)-/, ''))}${p.dark && !p.shot.endsWith('-dark') ? '-dark' : ''}.png`, w, h, html: draw(p) }));
const lookOf = (p) => (p.dark ? ink : flapped);

const padPage = (w, h, p) => lookOf(p).mac(w, h, { ...p, frame: tablet, width: 0.86, top: 0.235 });
/** A screen alone, for places where the store wants no words or art around it. */
const plain = (shot, w, h) => page(w, h, PAPER, `<img src="${screen(shot)}" style="width:${w}px;height:${h}px;object-fit:cover;object-position:top;display:block">`);

/** Each of these screens in light, then in dark. */
const PLAIN = (shots) => shots.flatMap((shot) => [{ shot }, { shot: `${shot}-dark` }]);

/** Three phones coming out of the open envelope, one light, one in both, one dark: `cx` its middle, `top` the middle phone's, `pw` a phone's width. */
function trio(w, h, { cx, top, pw, seam, tone = T.violet, shots = ['phone-thread', 'phone-inbox', 'phone-month'], words = '' }) {
  const ew = pw * 3.95, ex = cx - ew / 2, ey = seam - pw * 0.42, eh = Math.max(h - ey, 0) + pw * 0.4;
  const e = open(ex, ey, ew, eh, tone, { flap: (pw * 0.62) / eh, dip: (pw * 0.42) / eh, corner: 0.035 });
  const gap = pw * 1.1;
  return page(w, h, tone.tint, `${words}${layer(w, h, e.back, 0)}
  ${phone(shots[0], cx - pw / 2 - gap, top + pw * 0.28, pw, { mode: 'light' })}${phone(shots[2], cx - pw / 2 + gap, top + pw * 0.28, pw, { mode: 'dark' })}${phone(shots[1], cx - pw / 2, top, pw)}
  ${layer(w, h, e.pocket, 2)}`);
}
/** The window coming out of the open envelope. */
function win(w, h, { cx, top, ww, seam, tone = T.violet, shot = MAC[0].shot, words = '' }) {
  const ew = ww * 1.24, ex = cx - ew / 2, ey = seam - ww * 0.16, eh = Math.max(h - ey, 0) + ww * 0.1;
  const e = open(ex, ey, ew, eh, tone, { flap: (ww * 0.2) / eh, dip: (ww * 0.16) / eh, corner: 0.035 });
  return page(w, h, tone.tint, `${words}${layer(w, h, e.back, 0)}${windowed(shot, cx - ww / 2, top, ww)}${layer(w, h, e.pocket, 2)}`);
}
/** The letter alone, with the name over it: covers, posters and share cards. */
function cover(w, h, { size, nameTop, sheetTop, seam, line = '', tone = T.violet, wide = 1.02, flap = 0.26 }) {
  const ew = w * wide, ex = (w - ew) / 2, ey = seam - ew * 0.24, eh = h - ey + w * 0.05;
  const e = open(ex, ey, ew, eh, tone, { flap: (ew * flap) / eh, dip: (ew * 0.24) / eh, corner: 0.05 });
  const sw = ew * 0.72;
  return page(w, h, tone.tint, `<div style="position:absolute;left:0;top:${nameTop}px;width:${w}px;z-index:3;text-align:center;font:600 ${size}px/1 Geist;letter-spacing:${-size * 0.04}px;color:${INK}">${NAME}</div>
  ${line ? headline(line, w * 0.08, nameTop + size * 1.2, w * 0.84, size * 0.36, INK, { weight: 500 }) : ''}
  ${layer(w, h, e.back, 0)}${sheet((w - sw) / 2, sheetTop, sw, h * 0.7, tone)}${layer(w, h, e.pocket, 2)}`);
}
/** Name, line and envelope side by side: wide cards. */
const card = (w, h, line = TAGLINE, tone = T.violet) => letter.feature(w, h, tone, line);
const storeIcon = (size) => page(size, size, T.violet.base, icon(size, false));
const inline = (text, x, y, w, size) => headline(text, x, y, w, size, INK);

export const SET = [
  // Apple: iPhone, iPad and Mac screenshots; header, search and universal artwork (no alpha).
  ...each(IPHONE, 'apple/iphone-6.9-inch', 1320, 2868, (p) => lookOf(p).phone(1320, 2868, p)),
  ...each(IPHONE, 'apple/iphone-6.3-inch', 1206, 2622, (p) => lookOf(p).phone(1206, 2622, p)),
  ...each(IPAD, 'apple/ipad-13-inch', 2752, 2064, (p) => padPage(2752, 2064, p)),
  ...each(MAC, 'apple/mac', 2880, 1800, (p) => lookOf(p).mac(2880, 1800, p)),
  { file: 'apple/artwork/header-iphone-3840x1646.png', w: 3840, h: 1646, safe: [1097, 493, 1646, 661], html: trio(3840, 1646, { shots: TRIO, cx: 1920, top: 300, pw: 540, seam: 1330 }) },
  { file: 'apple/artwork/header-mac-3840x1646.png', w: 3840, h: 1646, safe: [1097, 493, 1646, 661], html: win(3840, 1646, { cx: 1920, top: 250, ww: 1660, seam: 1190 }) },
  { file: 'apple/artwork/search-iphone-3840x2560.png', w: 3840, h: 2560, safe: [836, 765, 2168, 1030], html: trio(3840, 2560, { shots: TRIO, cx: 1920, top: 1060, pw: 800, seam: 2300, words: inline(TAGLINE, 500, 770, 2840, 190) }) },
  { file: 'apple/artwork/search-mac-3840x2560.png', w: 3840, h: 2560, safe: [836, 765, 2168, 1030], html: win(3840, 2560, { cx: 1920, top: 1060, ww: 2160, seam: 2230, words: inline(TAGLINE, 500, 770, 2840, 190) }) },
  { file: 'apple/artwork/universal-5244x2950.png', w: 5244, h: 2950, safe: [1921, 660, 1402, 962], html: trio(5244, 2950, { shots: TRIO, cx: 2622, top: 640, pw: 560, seam: 1610 }) },
  // Google Play: phone shots with a short line, tablet shots without words, a banner without a device.
  ...each(PHONE, 'google/phone', 1440, 2560, (p) => lookOf(p).phone(1440, 2560, p)),
  ...each(PLAIN(['tablet10-inbox', 'tablet10-month']), 'google/tablet', 2560, 1440, (p) => plain(p.shot, 2560, 1440)),
  { file: 'google/banner-1024x500.png', w: 1024, h: 500, html: card(1024, 500) },
  { file: 'google/icon-512.png', w: 512, h: 512, max: 1024 * 1024, html: storeIcon(512) },
  // Microsoft Store: plain screens, artwork with the name in the top two thirds, a hero without words.
  ...each(PLAIN(WINDOWS), 'microsoft/screens', 3840, 2160, (p) => plain(p.shot, 3840, 2160)),
  { file: 'microsoft/poster-1440x2160.png', w: 1440, h: 2160, html: cover(1440, 2160, { size: 270, nameTop: 210, sheetTop: 640, seam: 1450 }) },
  { file: 'microsoft/box-2160x2160.png', w: 2160, h: 2160, html: cover(2160, 2160, { size: 330, nameTop: 170, sheetTop: 610, seam: 1440, wide: 0.86, flap: 0.2 }) },
  { file: 'microsoft/hero-3840x2160.png', w: 3840, h: 2160, html: win(3840, 2160, { cx: 1920, top: 190, ww: 2200, seam: 1430, shot: 'desktop-calendar', tone: T.coral }) },
  { file: 'microsoft/tile-300x300.png', w: 300, h: 300, html: storeIcon(300) },
  // GitHub: the picture on each repository's front page, and the card shown when it is shared.
  { file: 'github/desktop-light.png', w: 2960, h: 1840, html: flapped.mac(2960, 1840, { ...MAC_PAGE[0], mode: 'light' }) },
  { file: 'github/desktop-dark.png', w: 2960, h: 1840, html: ink.mac(2960, 1840, { ...MAC_PAGE[3], text: TAGLINE }) },
  { file: 'github/ios.png', w: 3200, h: 1800, html: trio(3200, 1800, { shots: TRIO, cx: 1600, top: 590, pw: 640, seam: 1610, words: wordmark(0, 130, 130, INK, 3200) + inline('For iPhone and iPad.', 300, 380, 2600, 110) }) },
  { file: 'github/android.png', w: 3200, h: 1800, html: trio(3200, 1800, { cx: 1600, top: 590, pw: 640, seam: 1610, tone: T.fern, words: wordmark(0, 130, 130, INK, 3200) + inline('For Android phones and tablets.', 300, 380, 2600, 110) }) },
  { file: 'github/core.png', w: 3200, h: 1600, html: card(3200, 1600, 'One mail engine for the Mac, iPhone and Android.', T.coral) },
  { file: 'github/share-desktop-1280x640.png', w: 1280, h: 640, html: card(1280, 640) },
  { file: 'github/share-ios-1280x640.png', w: 1280, h: 640, html: card(1280, 640, 'Mail and calendar for iPhone and iPad.', T.coast) },
  { file: 'github/share-android-1280x640.png', w: 1280, h: 640, html: card(1280, 640, 'Mail and calendar for Android.', T.fern) },
  { file: 'github/share-core-1280x640.png', w: 1280, h: 640, html: card(1280, 640, 'The mail engine inside every app.', T.coral) },
  // For posts and links anywhere else.
  { file: 'social/link-1200x630.png', w: 1200, h: 630, html: card(1200, 630) },
  { file: 'social/square-1080x1080.png', w: 1080, h: 1080, html: cover(1080, 1080, { size: 150, nameTop: 90, sheetTop: 390, seam: 800, line: TAGLINE, wide: 0.8 }) },
  { file: 'social/story-1080x1920.png', w: 1080, h: 1920, html: flapped.phone(1080, 1920, PHONE[0]) },
  { file: 'social/banner-1500x500.png', w: 1500, h: 500, html: card(1500, 500) },
];
