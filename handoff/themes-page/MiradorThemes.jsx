// A draft against stand-ins: keep the page's order, words and class names, and use the site's
// own parts (PageHero, SiteText and siteCopy.json, the api client, the not-found page, the
// modal) in place of what is written out here.
import { useEffect, useRef, useState } from 'react';
import ThemeWindow from './ThemeWindow';

const GROUPS = [
    {
        id: 'made', title: 'Made for Mirador', note: 'New color sets, drawn for this app.',
        has: (theme) => !theme.in_app && !theme.palette && !theme.by,
    },
    {
        id: 'shared', title: 'Shared by people who use it', note: 'Color sets people made and sent in.',
        has: (theme) => !theme.in_app && !theme.palette && theme.by,
    },
    {
        id: 'known', title: 'Palettes you may know',
        note: 'Other people made these colors and share them under an open license. They’re fitted to Mirador here, and each one links to its maker.',
        has: (theme) => !theme.in_app && theme.palette,
    },
    {
        id: 'built-in', title: 'Already in Mirador',
        note: <>Nothing to copy. Pick these in <strong>Settings → Appearance → Colors</strong>.</>,
        has: (theme) => theme.in_app,
    },
];

// What Mirador pastes: the name and the two sides, nothing else the file says.
export const themeText = ({ name, light, dark }) => JSON.stringify({ name, light, dark }, null, 2);

function CopyTheme({ theme, onRefused }) {
    const [copied, setCopied] = useState(false);
    const timer = useRef();
    useEffect(() => () => clearTimeout(timer.current), []);
    const copy = async () => {
        try {
            await navigator.clipboard.writeText(themeText(theme));
        } catch {
            onRefused(theme);
            return;
        }
        setCopied(true);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setCopied(false), 2000);
    };
    return (
        <>
            <button type="button" className="mc-btn" data-variant={copied ? 'primary' : undefined} onClick={copy} aria-label={copied ? `Copied ${theme.name}` : `Copy theme ${theme.name}`}>
                {copied ? 'Copied' : 'Copy theme'}
            </button>
            <span className="sr-only" role="status">{copied ? `${theme.name} copied` : ''}</span>
        </>
    );
}

export function ThemeGallery({ themes, licensesUrl, shareUrl, onRefused }) {
    const [side, setSide] = useState(() => (window.matchMedia?.('(prefers-color-scheme: light)').matches ? 'light' : 'dark'));
    return (
        <div className="mc-themes">
            <div className="mc-themes__bar">
                <div className="mc-themes__switch" role="group" aria-label="Show themes in">
                    {['light', 'dark'].map((name) => (
                        <button key={name} type="button" aria-pressed={side === name} onClick={() => setSide(name)}>{name === 'light' ? 'Light' : 'Dark'}</button>
                    ))}
                </div>
                <p>Each theme has a light and a dark side. You copy both at once.</p>
            </div>
            {GROUPS.map((group) => ({ ...group, themes: themes.filter(group.has) })).filter((group) => group.themes.length).map((group) => (
                <section key={group.id} aria-labelledby={`themes-${group.id}`}>
                    <h2 id={`themes-${group.id}`}>{group.title}</h2>
                    <p className="mc-themes__note">{group.note}</p>
                    <ul className="mc-themes__grid">
                        {group.themes.map((theme) => (
                            <li key={theme.id} className="mc-themes__card">
                                <ThemeWindow side={theme[side]} dark={side === 'dark'} />
                                <div className="mc-themes__body">
                                    <div className="mc-themes__name">
                                        <h3>{theme.name}</h3>
                                        {theme.in_app ? <span>Already in Mirador</span> : <CopyTheme theme={theme} onRefused={onRefused} />}
                                    </div>
                                    <p>{theme.about}</p>
                                    {theme.palette && <p className="mc-themes__credit">Colors by <a href={theme.palette.url} target="_blank" rel="noopener noreferrer">{theme.palette.by}</a>, {theme.palette.license} license</p>}
                                    {theme.by && <p className="mc-themes__credit">Made by <a href={`https://github.com/${theme.by}`} target="_blank" rel="noopener noreferrer">{theme.by}</a></p>}
                                </div>
                            </li>
                        ))}
                    </ul>
                </section>
            ))}
            <section aria-labelledby="themes-share">
                <h2 id="themes-share">Share your own</h2>
                <p className="mc-themes__note">Pick your colors under <strong>Custom</strong>, choose <strong>Copy</strong> next to <strong>Theme as JSON</strong>, and send them as a pull request on GitHub. Your theme shows here once it’s accepted, with your name on it.</p>
                <a className="mc-btn" data-variant="primary" href={shareUrl} target="_blank" rel="noopener noreferrer">Share a theme on GitHub</a>
            </section>
            <section aria-labelledby="themes-know">
                <h2 id="themes-know">Good to know</h2>
                <p className="mc-themes__note">Themes work on the computer app. The phone apps have their own color sets. Mirador loads nothing from this page: a theme only gets into the app when you paste it. The <a href={licensesUrl} target="_blank" rel="noopener noreferrer">licenses of the palettes</a> are on GitHub.</p>
            </section>
        </div>
    );
}
