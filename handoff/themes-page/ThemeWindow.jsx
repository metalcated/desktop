import { windowColors } from './themeColors';

// A small Mirador window in a theme's colors, on made-up mail. A picture: hidden from screen
// readers, since the card says in words what the theme is.
const FOLDERS = [['Important', '3', '--window-accent'], ['Team', '4'], ['Calendar', '2'], ['Newsletters', '31']];
const MAILBOX = [['Starred', '', '--window-star'], ['Reminders', '2'], ['Done', '', '--window-done'], ['Trash', '', '--window-alert']];
const MAIL = [
    ['Mira, Jonah', 'Q4 launch plan, final review', 'Attached the deck with the updated timeline', '8:41', '--window-accent', true],
    ['Payments', 'November payout', 'Arrives November 22 in your account', '8:31', '--window-done', true],
    ['Ana Petrovic', 'Lisbon offsite', 'Flights booked. Everyone lands Thursday', '7:58', '--window-star', false],
    ['Task Board', '3 issues assigned', 'Command palette matching', '7:05', '--window-alert', false],
];

const Folder = ([name, count, color], index, picked) => (
    <span key={name} className="mc-theme-window__folder" data-picked={picked && index === 0 ? 'true' : undefined}>
        <i style={color ? { background: `var(${color})` } : undefined} />
        {name}
        <b>{count}</b>
    </span>
);

export default function ThemeWindow({ side, dark }) {
    return (
        <div className="mc-theme-window" style={windowColors(side, dark)} aria-hidden="true">
            <div className="mc-theme-window__side">
                <span className="mc-theme-window__dots"><i /><i /><i /></span>
                <span className="mc-theme-window__search">Search mail</span>
                {FOLDERS.map((folder, index) => Folder(folder, index, true))}
                <span className="mc-theme-window__heading">Mailbox</span>
                {MAILBOX.map((folder, index) => Folder(folder, index, false))}
            </div>
            <div className="mc-theme-window__list">
                <span className="mc-theme-window__tabs"><b>All</b><span>Unread</span></span>
                {MAIL.map(([from, subject, start, time, color, unread], index) => (
                    <div key={from} className="mc-theme-window__mail" data-picked={index === 0 ? 'true' : undefined} data-unread={unread ? 'true' : undefined}>
                        <i style={{ background: `var(${color})` }}>{from[0]}</i>
                        <div>
                            <span className="mc-theme-window__from"><span>{from}</span><time>{time}</time></span>
                            <span className="mc-theme-window__subject">{subject}</span>
                            <span className="mc-theme-window__start">{start}</span>
                        </div>
                    </div>
                ))}
            </div>
            <div className="mc-theme-window__read">
                <span className="mc-theme-window__title">Q4 launch plan, final review</span>
                <span className="mc-theme-window__sender"><b>Mira Kovač</b> to Nora</span>
                <p>Hi Nora,</p>
                <p>Final deck is attached with the updated timeline. We pushed the public launch to December 9.</p>
                <p><u>See the shared notes</u></p>
                <span className="mc-theme-window__acts"><b>Reply</b><span>Done</span><em>Delete</em></span>
            </div>
        </div>
    );
}
