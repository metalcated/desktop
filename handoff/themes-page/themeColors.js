// The colors a Mirador window draws with, worked out from the eight a theme names. The rules
// are the app's own (custom_palette and of_palette in src/theme.rs of mirador-desktop), so a
// theme looks on this site as it does in the app.

const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const toHex = (rgb) => `#${rgb.map((value) => Math.round(value).toString(16).padStart(2, '0')).join('')}`;

export const mix = (from, to, amount) => {
    const target = channels(to);
    return toHex(channels(from).map((value, index) => value + (target[index] - value) * amount));
};

const luminance = (hex) => {
    const [red, green, blue] = channels(hex).map((value) => {
        const part = value / 255;
        return part <= 0.03928 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};

export const contrast = (one, other) => {
    const [bright, dim] = [luminance(one), luminance(other)].sort((a, b) => b - a);
    return (bright + 0.05) / (dim + 0.05);
};

const toHsl = (hex) => {
    const [red, green, blue] = channels(hex).map((value) => value / 255);
    const max = Math.max(red, green, blue);
    const min = Math.min(red, green, blue);
    const light = (max + min) / 2;
    const range = max - min;
    if (!range) return [0, 0, light];
    const hue = max === red ? ((green - blue) / range + 6) % 6
        : max === green ? (blue - red) / range + 2 : (red - green) / range + 4;
    return [hue / 6, range / (1 - Math.abs(2 * light - 1)), light];
};

const fromHsl = ([hue, saturation, light]) => {
    const reach = saturation * Math.min(light, 1 - light);
    return toHex([0, 8, 4].map((offset) => {
        const at = (offset + hue * 12) % 12;
        return 255 * (light - reach * Math.max(-1, Math.min(at - 3, 9 - at, 1)));
    }));
};

// `ink` as it is when it reads on every one of `grounds`, else moved along its own hue toward
// white (dark) or black (light), just far enough to.
const readable = (ink, grounds, dark, ratio = 4.55) => {
    const reads = (color) => grounds.every((ground) => contrast(color, ground) >= ratio);
    if (reads(ink)) return ink;
    const [hue, saturation, from] = toHsl(ink);
    const end = dark ? 1 : 0;
    if (!reads(fromHsl([hue, saturation, end]))) return fromHsl([hue, saturation, end]);
    let [faint, enough] = [from, end];
    for (let step = 0; step < 16; step += 1) {
        const middle = (faint + enough) / 2;
        if (reads(fromHsl([hue, saturation, middle]))) enough = middle;
        else faint = middle;
    }
    return fromHsl([hue, saturation, enough]);
};

export function windowColors(side, dark) {
    const { background, text, sidebar, sidebar_text: sideText, accent, alert, star, done } = side;
    const ink = dark ? '#ffffff' : '#000000';
    const [hover, selected] = dark ? [0.045, 0.13] : [0.035, 0.09];
    const hovered = (ground) => mix(ground, ink, hover);
    const raised = dark ? mix(background, text, 0.04) : mix(background, '#ffffff', 0.6);
    const row = mix(background, accent, selected);
    const sideRow = mix(sidebar, accent, selected);
    const grounds = [background, raised, sidebar].flatMap((ground) => [ground, hovered(ground)]);
    const listGrounds = [...grounds, row, hovered(row)];
    const sideGrounds = [sidebar, sideRow, hovered(sideRow)];
    return {
        '--window': background,
        '--window-text': text,
        '--window-text-2': mix(background, text, 0.8),
        '--window-text-3': readable(mix(background, text, 0.58), listGrounds, dark),
        '--window-row': row,
        '--window-line': mix(background, ink, 0.07),
        '--window-edge': mix(background, ink, dark ? 0.13 : 0.12),
        '--window-side': sidebar,
        '--window-side-text': sideText,
        '--window-side-text-2': mix(sidebar, sideText, 0.8),
        '--window-side-text-3': readable(mix(sidebar, sideText, 0.58), sideGrounds, dark),
        '--window-side-row': sideRow,
        '--window-side-field': hovered(sidebar),
        '--window-accent': accent,
        '--window-button': readable(accent, ['#ffffff'], false),
        '--window-alert': alert,
        '--window-error': readable(alert, [background, raised, hovered(raised)], dark),
        '--window-star': star,
        '--window-done': done,
    };
}
