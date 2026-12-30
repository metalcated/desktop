// The drawing kit for Mirador's store and promo pictures. Everything is one solid colour next
// to another: no gradients, no shadows, no blur (draw.mjs refuses a page that has any).
import { readFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../..');

/** The words, in one place: change the name here and every picture follows. */
export const NAME = process.env.STORE_NAME || 'Mirador';
export const TAGLINE = process.env.STORE_TAGLINE || 'Email can do *better.*';

/** One colour family for each picture, taken from the app icons. */
export const TONES = {
  violet: { base: '#5B45D6', deep: '#3F2FB0', mid: '#6250DE', lite: '#7E6DF6', tint: '#E9E4FD', on: '#FFFFFF' },
  coast: { base: '#1F7FD6', deep: '#125A9E', mid: '#1F7FD6', lite: '#4A9DE6', tint: '#DCEDFC', on: '#FFFFFF' },
  fern: { base: '#1E7F5C', deep: '#12573E', mid: '#1E7F5C', lite: '#36A077', tint: '#DDF1E8', on: '#FFFFFF' },
  rose: { base: '#E0547F', deep: '#A8315A', mid: '#D2466F', lite: '#EE7A9C', tint: '#FCE3EB', on: '#FFFFFF' },
  coral: { base: '#F0574A', deep: '#C23C30', mid: '#F0574A', lite: '#FF7F72', tint: '#FFE6E2', on: '#FFFFFF' },
  amber: { base: '#FFB75E', deep: '#C67A1C', mid: '#F2A446', lite: '#FFCB87', tint: '#FFF0DB', on: '#17181C' },
};
export const INK = '#17181C';
export const PAPER = '#FFFFFF';

const data = (file, type) => `data:${type};base64,${readFileSync(file).toString('base64')}`;
const font = (name) => data(path.join(root, 'assets/fonts', name), 'font/ttf');
export const FONTS = `
@font-face{font-family:Geist;font-weight:400;src:url(${font('Geist-Regular.ttf')})}
@font-face{font-family:Geist;font-weight:500;src:url(${font('Geist-Medium.ttf')})}
@font-face{font-family:Geist;font-weight:600;src:url(${font('Geist-SemiBold.ttf')})}
@font-face{font-family:Heading;src:url(${font('Heading-Regular.ttf')})}
@font-face{font-family:Heading;font-style:italic;src:url(${font('Heading-Italic.ttf')})}`;
/** The app's own heading font, for the name and the big lines. It has one weight; the rest is Geist. */
export const heading = (size, line = 1) => `font:400 ${size}px/${line} Heading;letter-spacing:-0.03em;`;

const shots = process.env.STORE_SHOTS || path.join(here, 'shots');
/** A screen of the app, or a plain stand-in that says which one is missing. */
export function screen(name) {
  const file = path.join(shots, `${name}.png`);
  if (!existsSync(file)) throw new Error(`missing screen: ${file}`);
  return data(file, 'image/png');
}
/** The screen from the system itself (`iphone-inbox`) when it has been taken, at least `least` pixels across, else the one that stands in for it (`phone-inbox`). */
export const own = (kind, standIn, least = 0) => {
  const name = standIn.replace(/^[a-z]+/, kind);
  const fits = (file) => existsSync(file) && readFileSync(file).readUInt32BE(16) >= least; // a PNG's width
  return ['', '-dark'].every((mode) => fits(path.join(shots, `${name}${mode}.png`))) ? name : standIn;
};

/** The closed envelope of the app icon, as one flat drawing. */
export const envelope = (size, { body = PAPER, seam = TONES.violet.base, fold = '#CDC5F6' } = {}, style = '') => `
<svg width="${size}" height="${size * 0.7011}" viewBox="164 268 696 488" style="display:block;${style}">
<defs><clipPath id="env"><rect x="164" y="268" width="696" height="488" rx="72"/></clipPath></defs>
<g clip-path="url(#env)"><rect x="164" y="268" width="696" height="488" fill="${body}"/>
<path d="M164 756 L415 528.5 M860 756 L609 528.5" stroke="${fold}" stroke-width="16" stroke-linecap="round" fill="none"/>
<path d="M144 306 L462 567 Q512 606 562 567 L880 306" fill="none" stroke="${seam}" stroke-width="44" stroke-linejoin="round"/></g></svg>`;

/** The app's own icon, Sealed, as scripts/app-icons.py draws it: the one shaded thing in a picture, so it goes in as an image. */
const sealed = () => {
  const art = readFileSync(path.join(root, 'assets/app-icon-source/envelope.svg'), 'utf8');
  const back = '<linearGradient id="back" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8B7CFF"/><stop offset="1" stop-color="#4A34C9"/></linearGradient>';
  const svg = art.replace('<defs>', `<defs>${back}`).replace('</defs>', '</defs><rect width="1024" height="1024" fill="url(#back)"/>');
  return `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}`;
};
/** That icon at `size`; square where a store rounds it, or cut to the app's rounded tile. */
export const icon = (size, round = true) => `<img src="${sealed()}" style="width:${size}px;height:${size}px;display:block;border-radius:${round ? size * 0.225 : 0}px">`;

const absolute = (x, y, w, h, extra = '') => `position:absolute;left:${x}px;top:${y}px;width:${w}px;height:${h}px;${extra}`;
export const at = absolute;

/** A closed shape with its corners rounded, from its points: [x, y, radius]. */
export function rounded(points) {
  const n = points.length;
  let d = '';
  for (let i = 0; i < n; i++) {
    const [x, y, r = 0] = points[i];
    const [px, py] = points[(i + n - 1) % n];
    const [nx, ny] = points[(i + 1) % n];
    const a = Math.hypot(px - x, py - y), b = Math.hypot(nx - x, ny - y);
    const ra = Math.min(r, a / 2), rb = Math.min(r, b / 2);
    const from = [x + ((px - x) / a) * ra, y + ((py - y) / a) * ra];
    const to = [x + ((nx - x) / b) * rb, y + ((ny - y) / b) * rb];
    d += `${i ? 'L' : 'M'}${from[0].toFixed(1)} ${from[1].toFixed(1)} Q${x} ${y} ${to[0].toFixed(1)} ${to[1].toFixed(1)} `;
  }
  return `${d}Z`;
}

/** An open envelope as wide as asked: its back (behind what it holds) and its pocket (in front). */
export function open(x, y, w, h, tone, { flap = 0.42, dip = 0.46, corner = 0.05 } = {}) {
  const r = w * corner, cx = x + w / 2, tip = y - h * flap, bottom = y + h;
  const back = `<path d="${rounded([[x, bottom, r], [x, y, r], [cx, tip, r * 2.2], [x + w, y, r], [x + w, bottom, r]])}" fill="${tone.deep}"/>`;
  const seamY = y + h * dip;
  const side = `<path d="${rounded([[x, bottom, r], [x, y + r * 0.2, r * 0.5], [cx, seamY + h * 0.12, r * 0.6], [x + w, y + r * 0.2, r * 0.5], [x + w, bottom, r]])}" fill="${tone.mid}"/>`;
  const front = `<path d="${rounded([[x + r * 0.35, bottom - r * 0.18, r * 0.9], [cx, seamY, r * 2.6], [x + w - r * 0.35, bottom - r * 0.18, r * 0.9], [x + w - r, bottom, r * 0.6], [x + r, bottom, r * 0.6]])}" fill="${tone.lite}"/>`;
  return { back, pocket: side + front };
}

export const layer = (w, h, inside, z = 0) => `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" style="position:absolute;inset:0;z-index:${z}">${inside}</svg>`;

/** The clock, Wi-Fi and battery a phone shows above an app (the sample screens come without). */
const bar = (w, color, system) => {
  const u = w / 400;
  const wifi = `<path d="M8 11.2 L10.6 8.4 A3.7 3.7 0 0 0 5.4 8.4 Z M8 3.1 C10.7 3.1 13 4.2 14.7 5.9 L13.2 7.5 A7.3 7.3 0 0 0 2.8 7.5 L1.3 5.9 C3 4.2 5.3 3.1 8 3.1 Z" fill="${color}"/>`;
  const cell = `<g fill="${color}"><rect x="0" y="8" width="3" height="4" rx=".8"/><rect x="4.6" y="6" width="3" height="6" rx=".8"/><rect x="9.2" y="3.6" width="3" height="8.4" rx=".8"/><rect x="13.8" y="1" width="3" height="11" rx=".8"/></g>`;
  const battery = `<rect x=".6" y=".6" width="22.8" height="11.8" rx="3.6" fill="none" stroke="${color}" stroke-width="1.2" opacity=".45"/><rect x="2.4" y="2.4" width="19.2" height="8.2" rx="2" fill="${color}"/><path d="M25 4.6 a2.4 2.4 0 0 1 0 3.9 Z" fill="${color}" opacity=".5"/>`;
  return `<div style="position:absolute;left:0;right:0;top:0;height:${u * 44}px;color:${color};font:600 ${u * 15}px Geist;display:flex;align-items:center;justify-content:space-between;padding:${u * 6}px ${u * 26}px 0 ${u * 30}px;box-sizing:border-box">
  <span>9:41</span><span style="display:flex;gap:${u * 6}px;align-items:center">
  <svg width="${u * 17}" height="${u * 12}" viewBox="0 0 17 12">${cell}</svg><svg width="${u * 16}" height="${u * 12}" viewBox="0 0 16 12">${wifi}</svg><svg width="${u * 26}" height="${u * 13}" viewBox="0 0 27 13">${battery}</svg></span></div>`;
};

/** Light, dark, or both: the same screen twice, the dark one from a slanted cut to the right. `draw(name, dark)` gives one. */
function modes(shot, mode, draw, [top, bottom] = [64, 36]) {
  if (mode === 'light') return draw(shot, false);
  if (mode === 'dark') return draw(`${shot}-dark`, true);
  return `${draw(shot, false)}<div style="position:absolute;inset:0;clip-path:polygon(${top}% 0,101% 0,101% 101%,${bottom}% 101%)">${draw(`${shot}-dark`, true)}</div>`;
}
const DARK = '#0E0E12';
/** Where the cut starts at the top and ends at the bottom of a wide screen, in percent. */
const CUT = [60, 44];

/** A phone, flat: one solid edge around a screen. `y` is its top; it runs on below the picture. */
export function phone(shot, x, y, w, { edge = INK, ratio = 2, mode = 'both', z = 1 } = {}) {
  // An iPhone's own picture is the whole screen, its status bar included.
  const whole = shot.startsWith('iphone-');
  if (whole) ratio = 2868 / 1320;
  const e = w * 0.026, sw = w - e * 2, r = w * 0.135, barH = whole ? 0 : (sw / 400) * 44;
  const h = sw * ratio + barH + e * 2;
  const draw = (name, dark) => `<div style="position:absolute;inset:0;background:${dark ? DARK : PAPER}">${whole ? '' : bar(sw, dark ? PAPER : INK)}<img src="${screen(name)}" style="position:absolute;left:0;top:${barH}px;width:${sw}px;display:block"></div>`;
  return `<div style="${absolute(x, y, w, h, `z-index:${z};background:${edge};border-radius:${r}px`)}">
  <div style="${absolute(e, e, sw, h - e * 2, `border-radius:${r - e}px;overflow:hidden`)}">${modes(shot, mode, draw)}</div></div>`;
}

/** A tablet on its side, flat. */
export function tablet(shot, x, y, w, { edge = INK, ratio = 0.7267, mode = 'both', z = 1 } = {}) {
  if (shot.startsWith('ipad-')) ratio = 1668 / 2420;
  const e = w * 0.014, sw = w - e * 2, r = w * 0.032;
  const draw = (name) => `<img src="${screen(name)}" style="position:absolute;left:0;top:0;width:${sw}px;display:block">`;
  return `<div style="${absolute(x, y, w, sw * ratio + e * 2, `z-index:${z};background:${edge};border-radius:${r}px`)}">
  <div style="${absolute(e, e, sw, sw * ratio, `border-radius:${r - e}px;overflow:hidden`)}">${modes(shot, mode, draw, CUT)}</div></div>`;
}

/** The app's window on a computer, with a thin solid edge. */
export function windowed(shot, x, y, w, { ratio = 0.625, edge = INK, line = 3, radius = 0.011, mode = 'both', z = 1 } = {}) {
  const r = w * radius;
  // The Mac's sidebar is see-through in its picture, so it needs its own colour behind it, not the edge's.
  const draw = (name, dark) => `<img src="${screen(name)}" style="position:absolute;left:0;top:0;width:${w}px;height:${w * ratio}px;object-fit:cover;object-position:top;display:block;background:${dark ? DARK : PAPER}">`;
  return `<div style="${absolute(x - line, y - line, w + line * 2, w * ratio + line * 2, `z-index:${z};background:${edge};border-radius:${r + line}px`)}">
  <div style="${absolute(line, line, w, w * ratio, `border-radius:${r}px;overflow:hidden`)}">${modes(shot, mode, draw, CUT)}</div></div>`;
}

/** The big line at the top; `*word*` is the stressed one, slanted as on the app's first page. `small`: a line under the name. */
export const headline = (text, x, y, w, size, color, { align = 'center', small = false, z = 3 } = {}) =>
  `<div style="position:absolute;left:${x}px;top:${y}px;width:${w}px;z-index:${z};${small ? `font:500 ${size}px/1.12 Geist;letter-spacing:-0.03em;` : heading(size, 1.1)}color:${color};text-align:${align};text-wrap:balance">${small ? text.replaceAll('*', '') : text.replace(/\*(.+?)\*/g, '<em>$1</em>')}</div>`;

export const page = (w, h, bg, inside) => `<!doctype html><meta charset="utf-8"><style>${FONTS}
*{margin:0}html,body{width:${w}px;height:${h}px;overflow:hidden;background:${bg};-webkit-font-smoothing:antialiased}</style><body style="position:relative">${inside}`;
