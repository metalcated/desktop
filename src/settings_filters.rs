//! Settings › Filters: each account's filters (`mirador_core::filters`), and the page that
//! makes or edits one. The page shows what a filter matches as conditions, as Outlook's
//! rules have them: a part of the message, how it is compared, and what with; all of them
//! or any, and exceptions. Each way of comparing has its opposite beside it ("doesn't
//! contain", `rules::How::is_not`). A filter a search says is kept as that search, any other as its
//! rule (`mirador_core::rules`).
//!
//! A filter made from a message (Filter messages like this) starts with its sender, offers
//! the rest of what tells it apart (`rules::suggestions`), and says whether what the page
//! has now matches it (`filters::Sample`).
//!
//! An account that keeps mail in folders (`Mirador::has_folders`) moves matching mail to
//! one folder; elsewhere a filter adds a label and may skip the inbox, as on Gmail.

use super::*;
use mirador_core::filters::{Effort, Filter, Found, Sample};
use mirador_core::rules::{self, Condition, Field, How, Problem, Rule, Suggested};
use std::sync::LazyLock;

/// A filter to make, as the main window asks for it.
#[derive(Clone, Default)]
pub(crate) struct NewFilter {
    pub account: String,
    /// What it matches at first, as a search (Create filter, over a search's results).
    pub search: String,
    /// The messages it is made from (Filter messages like this).
    pub like: Vec<LikeMail>,
    /// The label or folder those messages are in now.
    pub place: Option<String>,
}

/// A message a filter is made from, as the list has it: enough to start with.
#[derive(Clone)]
pub(crate) struct LikeMail {
    /// Its row, or its conversation's.
    pub id: String,
    pub from: mail::Person,
    pub subject: String,
}

/// The most messages a filter is made from: past these, they say nothing new.
const LIKE_AT_MOST: usize = 10;

/// One account's filters, as read from its store.
pub(super) struct AccountFilters {
    pub id: String,
    pub list: Vec<Filter>,
}

/// The filter a dialog asks about before deleting it, as its row says it.
#[derive(Clone)]
pub(super) struct Deleting {
    account: String,
    id: String,
    title: String,
    detail: String,
}

/// One condition on the filter's page.
struct Line {
    field: Field,
    how: How,
    /// What it is compared with.
    input: Entity<TextInput>,
    _typed: gpui::Subscription,
}

/// A line's place on the page.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    When,
    Unless,
}

impl Side {
    fn of(self, edit: &mut Edit) -> &mut Vec<Line> {
        match self {
            Side::When => &mut edit.when,
            Side::Unless => &mut edit.unless,
        }
    }
}

/// What a filter is being made from.
#[derive(Default)]
struct Like {
    mails: Vec<LikeMail>,
    /// The conditions to pick from.
    offered: Vec<(Suggested, Condition)>,
    /// The messages, once read.
    read: Arc<Vec<Sample>>,
    /// How many of them the page's rule matches: `None` until it is known.
    fits: Option<usize>,
    /// The rule last tried on them.
    tried: Option<Rule>,
}

/// The filter being made or edited.
pub(super) struct Edit {
    account: String,
    /// The filter's id when editing one; `None` for a new one.
    id: Option<String>,
    archive: bool,
    read: bool,
    star: bool,
    trash: bool,
    /// One of `when` is enough.
    any: bool,
    when: Vec<Line>,
    unless: Vec<Line>,
    like: Like,
    /// The labels picked, or the one folder.
    places: Vec<String>,
    /// Also do it to the conversations that match now.
    also: bool,
    error: Option<SharedString>,
    /// How many conversations match now, once counted (`None`: not known), and whether
    /// that is all of them.
    count: Option<(usize, bool)>,
    /// What was last counted, so a count is asked again only when it changed.
    counted: Option<Rule>,
    /// Being saved: a second Save meanwhile does nothing.
    saving: bool,
}

pub(super) struct FiltersPane {
    /// The filter asking to be deleted, in a dialog.
    pub(super) deleting: Option<Deleting>,
    pub(super) list: Option<Vec<AccountFilters>>,
    reading: bool,
    edit: Option<Edit>,
    /// The account field's place in the window, as `SettingsWindow::sig_anchor`.
    pub(super) account_anchor: ChoiceAnchor,
    /// What was last done ("Done to 12 conversations", or why not), under the list.
    note: Option<SharedString>,
}

impl FiltersPane {
    pub(super) fn new() -> FiltersPane {
        FiltersPane {
            deleting: None,
            list: None,
            reading: false,
            edit: None,
            account_anchor: Default::default(),
            note: None,
        }
    }

    /// The account of the filter being made or edited.
    pub(super) fn account(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.account.as_str())
    }

    /// Leaves the filter's page; whether one was open.
    pub(super) fn leave(&mut self) -> bool {
        self.note = None;
        self.deleting = None;
        self.edit.take().is_some()
    }

    /// Whether the lists were read: what is shown stays until they are read again.
    pub(super) fn listed(&self) -> bool {
        self.list.is_some()
    }

    /// The page's title while a filter is made or edited.
    pub(super) fn title(&self) -> Option<SharedString> {
        let edit = self.edit.as_ref()?;
        Some(if edit.id.is_some() {
            t!("settings-filter-edit")
        } else {
            t!("settings-filter-new")
        })
    }
}

/// What is typed in a condition's field, as its values: "a OR b" is either. A pattern and a
/// search have an "or" of their own.
fn values_of(field: Field, how: How, typed: &str) -> Vec<String> {
    let whole = how.plain() == How::Pattern || field == Field::Words;
    let parts: Vec<&str> = if whole {
        vec![typed]
    } else {
        typed.split(" OR ").collect()
    };
    let parts = parts.into_iter().map(str::trim);
    parts.filter(|v| !v.is_empty()).map(String::from).collect()
}

/// A condition's values, as its field has them (`values_of` the other way).
fn typed_of(condition: &Condition) -> String {
    match condition.values.as_slice() {
        [one] => one.clone(),
        several if condition.how.plain() == How::Pattern => {
            let each: Vec<String> = several.iter().map(|v| format!("(?:{v})")).collect();
            each.join("|")
        }
        several => several.join(" OR "),
    }
}

/// What is offered for a filter about all of these messages: people as either of them, and
/// what a subject has only where it is the same in all.
fn offered_for(each: Vec<Vec<(Suggested, Condition)>>) -> Vec<(Suggested, Condition)> {
    let mut each = each.into_iter();
    let mut all = each.next().unwrap_or_default();
    for other in each {
        all.retain_mut(|(kind, condition)| {
            let Some((_, theirs)) = other.iter().find(|(k, _)| k == kind) else {
                return false;
            };
            if !condition.field.people() {
                return condition == theirs;
            }
            for value in &theirs.values {
                if !condition.values.contains(value) {
                    condition.values.push(value.clone());
                }
            }
            true
        });
    }
    all
}

/// The one a new filter starts with: the sender, or for mail from several, what they have
/// in common.
fn first_offer(offered: &[(Suggested, Condition)]) -> Option<&Condition> {
    let find = |kind: Suggested| offered.iter().find(|(k, _)| *k == kind).map(|(_, c)| c);
    let sender = find(Suggested::Sender);
    if sender.is_none_or(|c| c.values.len() > 1) {
        let domain = find(Suggested::Domain).filter(|c| c.values.len() == 1);
        let shared = domain
            .or_else(|| find(Suggested::Tag))
            .or_else(|| find(Suggested::Subject));
        if shared.is_some() {
            return shared;
        }
    }
    sender.or_else(|| offered.first().map(|(_, c)| c))
}

/// Whether two offers say the same thing more or less closely (a sender and their domain),
/// so picking one puts the other back.
fn alike(a: Suggested, b: Suggested) -> bool {
    let about = |kind: Suggested| match kind {
        Suggested::Sender | Suggested::Domain => 0,
        Suggested::Subject | Suggested::SubjectLike | Suggested::Tag => 1,
        Suggested::SentTo => 2,
    };
    about(a) == about(b)
}

/// What a condition can be about, in its first list. What has nothing to compare there is
/// there twice, with it and without it, and has no second list.
const PARTS: [(Field, Option<How>); 12] = [
    (Field::From, None),
    (Field::To, None),
    (Field::Cc, None),
    (Field::Recipient, None),
    (Field::Subject, None),
    (Field::Body, None),
    (Field::Text, None),
    (Field::File, None),
    (Field::Attachment, Some(How::Has)),
    (Field::Attachment, Some(How::HasNot)),
    (Field::Words, Some(How::Has)),
    (Field::Words, Some(How::HasNot)),
];

/// Whether a condition about this says how it compares in its first list (`PARTS`).
fn says_how(field: Field) -> bool {
    matches!(field, Field::Attachment | Field::Words)
}

/// A condition's part of the message, as its first list and a filter's line name it.
fn part_name(field: Field, how: How) -> SharedString {
    match (field, how) {
        (Field::Attachment, How::HasNot) => t!("settings-filter-no-attachment"),
        (Field::Words, How::HasNot) => t!("settings-filter-without-words"),
        _ => field_name(field),
    }
}

/// The part of a message, as the field's list and a filter's line name it.
fn field_name(field: Field) -> SharedString {
    match field {
        Field::From => t!("settings-filter-from"),
        Field::To => t!("settings-filter-to"),
        Field::Cc => t!("compose-cc"),
        Field::Recipient => t!("settings-filter-recipient"),
        Field::Subject => t!("settings-filter-subject"),
        Field::Body => t!("settings-filter-body"),
        Field::Text => t!("settings-filter-text"),
        Field::File => t!("settings-filter-file"),
        Field::Attachment => t!("settings-filter-attachment"),
        Field::Words => t!("settings-filter-words"),
    }
}

fn how_name(how: How) -> SharedString {
    match how {
        How::Has => t!("settings-filter-how-has"),
        How::Is => t!("settings-filter-how-is"),
        How::At => t!("settings-filter-how-at"),
        How::Starts => t!("settings-filter-how-starts"),
        How::Ends => t!("settings-filter-how-ends"),
        How::Pattern => t!("settings-filter-how-pattern"),
        How::HasNot => t!("settings-filter-how-has-not"),
        How::IsNot => t!("settings-filter-how-is-not"),
        How::AtNot => t!("settings-filter-how-at-not"),
        How::StartsNot => t!("settings-filter-how-starts-not"),
        How::EndsNot => t!("settings-filter-how-ends-not"),
        How::PatternNot => t!("settings-filter-how-pattern-not"),
    }
}

/// What a condition's empty field suggests.
fn hint(field: Field, how: How) -> SharedString {
    match (field, how.plain()) {
        (_, How::Pattern) => t!("settings-filter-pattern-placeholder"),
        (_, How::At) => t!("settings-filter-domain-placeholder"),
        (Field::Words, _) => t!("settings-filter-words-placeholder"),
        (field, How::Has) if field.people() => t!("settings-filter-from-placeholder"),
        _ => t!("settings-filter-any-placeholder"),
    }
}

/// A condition in words: "Subject contains invoice".
fn condition_line(condition: &Condition) -> String {
    let Condition { field, how, values } = condition;
    let what = values.join(&t!("settings-filter-or"));
    match field {
        Field::Attachment => part_name(*field, *how).to_string(),
        // A search says it by itself.
        Field::Words if !how.is_not() => what,
        Field::Words => format!("{} {what}", part_name(*field, *how)),
        _ => {
            let (field, how) = (field_name(*field), how_name(*how));
            t!(
                "settings-filter-line",
                field = field,
                how = how,
                what = what
            )
            .to_string()
        }
    }
}

/// What a filter matches, in a line: "From is ana@shop.example, subject contains invoice,
/// except Has an attachment".
pub(in crate::app) fn matches_line(filter: &Filter) -> String {
    let rule = filter.as_rule();
    let list = |conditions: &[Condition], with: &str| {
        let lines: Vec<String> = conditions.iter().map(condition_line).collect();
        lines.join(with)
    };
    let or = t!("settings-filter-or");
    let when = list(&rule.when, if rule.any { &or } else { ", " });
    if rule.unless.is_empty() {
        return when;
    }
    let unless = list(&rule.unless, &or);
    if when.is_empty() {
        return t!("settings-filter-line-only-unless", unless = unless).to_string();
    }
    t!("settings-filter-line-unless", when = when, unless = unless).to_string()
}

/// How many conversations `Found` is, and whether that is all.
fn counted(found: &Found) -> (usize, bool) {
    (found.conversations(), found.all)
}

impl SettingsWindow {
    /// Reads each account's filters from its store (open stores only), off the main
    /// thread. Blocking (disk), in the background.
    pub(super) fn read_filters(&mut self, cx: &mut Context<Self>) {
        if self.filters.reading {
            return;
        }
        self.filters.reading = true;
        let n = self.owner.read(cx);
        let stores: Vec<(String, Option<Arc<crate::store::Store>>)> = n
            .settings
            .accounts
            .iter()
            .map(|a| (a.id.clone(), n.store_of(&a.id)))
            .collect();
        cx.spawn(async move |this, cx| {
            let lists = cx
                .background_spawn(async move {
                    stores
                        .into_iter()
                        .filter_map(|(id, store)| {
                            let list = mirador_core::filters::list(&*store?);
                            Some(AccountFilters { id, list })
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |this, cx| {
                this.filters.reading = false;
                this.filters.list = Some(lists);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Opens the page for a new filter in `account`, filled from `search`.
    pub(super) fn new_filter(&mut self, account: String, search: &str, cx: &mut Context<Self>) {
        let search = search.to_string();
        let new = NewFilter {
            account,
            search,
            ..NewFilter::default()
        };
        self.new_filter_like(new, cx);
    }

    /// Opens the page for a new filter, filled from a search or from the messages it is to
    /// be like.
    pub(super) fn new_filter_like(&mut self, new: NewFilter, cx: &mut Context<Self>) {
        let NewFilter {
            account,
            search,
            mut like,
            place,
        } = new;
        like.truncate(LIKE_AT_MOST);
        let own = self.owner.read(cx).own_addresses(&account);
        let offered = offered_for(
            like.iter()
                .map(|mail| rules::suggestions(&mail.from, &[], &mail.subject, &own))
                .collect(),
        );
        let mut rule = Rule::of_search(&search);
        if rule.when.is_empty() && rule.unless.is_empty() {
            let first = first_offer(&offered).cloned();
            rule.when = vec![first.unwrap_or_else(|| Condition {
                field: Field::From,
                how: How::Has,
                values: Vec::new(),
            })];
        }
        let filter = Filter {
            labels: place.into_iter().collect(),
            ..Filter::default()
        };
        self.open_filter(account, None, rule, &filter, cx);
        if let Some(edit) = &mut self.filters.edit {
            edit.like.mails = like;
            edit.like.offered = offered;
        }
        self.read_likes(cx);
    }

    fn open_filter(
        &mut self,
        account: String,
        id: Option<String>,
        rule: Rule,
        filter: &Filter,
        cx: &mut Context<Self>,
    ) {
        let dark = self.owner.read(cx).dark;
        let lines = |conditions: &[Condition], cx: &mut Context<Self>| {
            conditions
                .iter()
                .map(|c| filter_line(c, dark, cx))
                .collect()
        };
        let when = lines(&rule.when, cx);
        let unless = lines(&rule.unless, cx);
        let labels = !self.owner.read(cx).has_folders(&account);
        self.filters.note = None;
        self.filters.edit = Some(Edit {
            account,
            id,
            // A move, where mail has labels: the label, and out of the inbox.
            archive: filter.archive || (labels && filter.move_to.is_some()),
            read: filter.read,
            star: filter.star,
            trash: filter.trash,
            any: rule.any,
            when,
            unless,
            like: Like::default(),
            places: filter
                .labels
                .iter()
                .chain(&filter.move_to)
                .cloned()
                .collect(),
            also: false,
            error: None,
            count: None,
            counted: None,
            saving: false,
        });
        self.count_filter(cx);
        cx.notify();
    }

    /// Reads the messages the filter is made from: what else they offer, and whether the
    /// filter matches them. Blocking (network, or what is kept), in the background.
    fn read_likes(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.filters.edit.as_ref() else {
            return;
        };
        let ids: Vec<String> = edit.like.mails.iter().map(|m| m.id.clone()).collect();
        let n = self.owner.read(cx);
        let own = n.own_addresses(&edit.account);
        let Some(client) = n
            .client_for(Some(&edit.account))
            .filter(|_| !ids.is_empty())
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let read = {
                let ids = ids.clone();
                cx.background_spawn(async move {
                    let read = ids.iter().map(|id| Sample::load(&*client, id));
                    let read: Option<Vec<Sample>> = read.map(|s| s.ok().flatten()).collect();
                    let read = read?;
                    let offered = read.iter().map(|sample| sample.suggestions(&own));
                    Some((offered_for(offered.collect()), read))
                })
                .await
            };
            this.update(cx, |this, cx| {
                // Not another's page, opened meanwhile.
                if let Some((offered, read)) = read
                    && let Some(edit) = &mut this.filters.edit
                    && edit.like.mails.iter().map(|m| &m.id).eq(&ids)
                {
                    edit.like.offered = offered;
                    edit.like.read = Arc::new(read);
                    this.try_filter(cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Tries the page's rule on the messages it is made from, when it changed since. In the
    /// background: a long message takes a moment.
    fn try_filter(&mut self, cx: &mut Context<Self>) {
        let rule = self.filter_rule(cx).tidied();
        let Some(like) = self.filters.edit.as_mut().map(|edit| &mut edit.like) else {
            return;
        };
        if like.read.is_empty() || like.tried.as_ref() == Some(&rule) {
            return;
        }
        like.tried = Some(rule.clone());
        let read = like.read.clone();
        cx.spawn(async move |this, cx| {
            let filter = Filter {
                rule: Some(rule),
                ..Filter::default()
            };
            let (filter, fits) = cx
                .background_spawn(async move {
                    let fits = if filter.problem().is_some() {
                        None
                    } else {
                        let each = read.iter().map(|sample| sample.matches(&filter));
                        let each: Option<Vec<bool>> = each.collect();
                        each.map(|each| each.into_iter().filter(|fits| *fits).count())
                    };
                    (filter, fits)
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(edit) = &mut this.filters.edit
                    && edit.like.tried == filter.rule
                {
                    edit.like.fits = fits;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The filter being made is for this account.
    pub(super) fn pick_filter_account(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.filters.edit
            && edit.account != id
        {
            edit.account = id;
            // Labels are each account's own.
            edit.places.clear();
            edit.counted = None;
            self.count_filter(cx);
        }
        cx.notify();
    }

    /// What the page's conditions say now, blank ones too.
    fn filter_rule(&self, cx: &App) -> Rule {
        let Some(edit) = &self.filters.edit else {
            return Rule::default();
        };
        let conditions = |lines: &[Line]| lines.iter().map(|line| line.condition(cx)).collect();
        Rule {
            any: edit.any,
            when: conditions(&edit.when),
            unless: conditions(&edit.unless),
        }
    }

    /// Its conditions changed, other than by typing: counted and tried again, and why it was
    /// not saved said no more.
    fn filter_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.filters.edit {
            edit.error = None;
        }
        self.count_filter(cx);
        self.try_filter(cx);
        cx.notify();
    }

    /// Counts the conversations the page's rule matches now, when it changed since the last
    /// count. Blocking (network: the account's search, and for a rule no search says, some of
    /// the messages it finds), in the background.
    fn count_filter(&mut self, cx: &mut Context<Self>) {
        let rule = self.filter_rule(cx).tidied();
        let Some(edit) = &mut self.filters.edit else {
            return;
        };
        if edit.counted.as_ref() == Some(&rule) {
            return;
        }
        edit.counted = Some(rule.clone());
        edit.count = None;
        let filter = Filter {
            rule: Some(rule.clone()),
            ..Filter::default()
        };
        let Some(client) = self
            .owner
            .read(cx)
            .client_for(Some(&edit.account))
            .filter(|_| filter.problem().is_none())
        else {
            cx.notify();
            return;
        };
        let account = edit.account.clone();
        cx.spawn(async move |this, cx| {
            let count = cx
                .background_spawn(async move {
                    let found = mirador_core::filters::matching(&*client, &filter, Effort::COUNT);
                    found.ok().map(|found| counted(&found))
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(edit) = &mut this.filters.edit
                    && edit.counted.as_ref() == Some(&rule)
                    && edit.account == account
                {
                    edit.count = count;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Adds a blank condition, about what no other is about yet, ready to type in.
    fn add_line(&mut self, side: Side, cx: &mut Context<Self>) {
        let Some(edit) = &mut self.filters.edit else {
            return;
        };
        let usual = [Field::From, Field::Subject, Field::Body, Field::To];
        let new = usual
            .into_iter()
            .find(|field| !side.of(edit).iter().any(|line| line.field == *field));
        let blank = Condition {
            field: new.unwrap_or(Field::Subject),
            how: How::Has,
            values: Vec::new(),
        };
        let line = filter_line(&blank, self.owner.read(cx).dark, cx);
        self.pending_focus = Some(line.input.read(cx).focus_handle(cx));
        if let Some(edit) = &mut self.filters.edit {
            side.of(edit).push(line);
        }
        cx.notify();
    }

    fn remove_line(&mut self, side: Side, n: usize, cx: &mut Context<Self>) {
        if let Some(edit) = &mut self.filters.edit {
            let lines = side.of(edit);
            if n < lines.len() {
                lines.remove(n);
            }
        }
        // Its button is gone: the keys stay by it.
        self.pending_focus = Some(self.stops.handle(Side::When.adds(), cx));
        self.filter_changed(cx);
    }

    /// Puts an offered condition in the filter, or takes it out again. One that says the same
    /// more or less closely gives way to it, and so does a condition with nothing in it.
    fn toggle_offer(&mut self, kind: Suggested, cx: &mut Context<Self>) {
        let Some(edit) = &self.filters.edit else {
            return;
        };
        let offered = &edit.like.offered;
        let Some((_, condition)) = offered.iter().find(|(k, _)| *k == kind).cloned() else {
            return;
        };
        let give_way: Vec<Condition> = offered
            .iter()
            .filter(|(k, _)| alike(*k, kind))
            .map(|(_, c)| c.clone())
            .collect();
        let is: Vec<Condition> = edit.when.iter().map(|line| line.condition(cx)).collect();
        let on = is.contains(&condition);
        let dark = self.owner.read(cx).dark;
        let line = (!on).then(|| filter_line(&condition, dark, cx));
        let blank = |c: &Condition| c.values.is_empty() && c.field != Field::Attachment;
        if let Some(edit) = &mut self.filters.edit {
            let mut at = is.iter();
            edit.when.retain(|_| {
                let gone = |c: &Condition| give_way.contains(c) || (!on && blank(c));
                at.next().is_none_or(|c| !gone(c))
            });
            edit.when.extend(line);
        }
        self.filter_changed(cx);
    }

    /// Saves the filter on its page, and with Also, does it to what matches now.
    pub(super) fn save_filter(&mut self, cx: &mut Context<Self>) {
        let rule = self.filter_rule(cx).tidied();
        let Some(edit) = self.filters.edit.as_mut().filter(|e| !e.saving) else {
            return;
        };
        let n = self.owner.read(cx);
        let folders = n.has_folders(&edit.account);
        let Some(store) = n.store_of(&edit.account) else {
            edit.error = Some(t!("settings-filter-not-saved"));
            cx.notify();
            return;
        };
        let account = edit.account.clone();
        let client = n.client_for(Some(&edit.account));
        let filter = Filter {
            id: edit.id.clone().unwrap_or_default(),
            query: String::new(),
            rule: Some(rule),
            archive: edit.archive && !(folders && !edit.places.is_empty()),
            read: edit.read,
            star: edit.star,
            labels: if folders {
                Vec::new()
            } else {
                edit.places.clone()
            },
            move_to: edit.places.first().cloned().filter(|_| folders),
            trash: edit.trash,
            made_ms: 0,
        };
        if let Some(problem) = filter.problem() {
            edit.error = Some(problem_words(&problem));
            cx.notify();
            return;
        }
        edit.saving = true;
        let also = edit.also;
        let working = n.writes.begin();
        let applying = also.then(|| n.writes.begin());
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_spawn({
                    let store = store.clone();
                    async move {
                        let _working = working;
                        mirador_core::filters::save(&store, filter)
                    }
                })
                .await;
            let filter = match saved {
                Ok(filter) => filter,
                Err(error) => {
                    this.update(cx, |this, cx| {
                        if let Some(edit) = this.filters.edit.as_mut().filter(|e| e.saving) {
                            edit.saving = false;
                            edit.error = Some(refusal(&error.to_string()));
                        }
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            this.update(cx, |this, cx| {
                // Not another's page, opened meanwhile.
                if this.filters.edit.as_ref().is_some_and(|e| e.saving) {
                    this.filters.edit = None;
                }
                this.filters.list = None;
                this.filters.note = None;
                cx.notify();
            })
            .ok();
            if !also {
                return;
            }
            // None: not connected, or the mail it matches could not be listed or changed.
            let done = cx
                .background_spawn(async move {
                    let _applying = applying;
                    let client = client?;
                    let found = mirador_core::filters::matching(&*client, &filter, Effort::APPLY);
                    let found = found.ok()?;
                    let ids = found.ids();
                    let done = mirador_core::filters::apply_to(&*client, &store, &filter, &ids);
                    let done = done.min(found.conversations());
                    (done > 0 || ids.is_empty()).then_some((done, found.all))
                })
                .await;
            this.update(cx, |this, cx| {
                this.filters.note = Some(match done {
                    Some((done, true)) => t!("settings-filter-applied", count = done as i64),
                    // It stopped before the oldest mail (`Effort::APPLY`).
                    Some((done, false)) => {
                        t!("settings-filter-applied-recent", count = done as i64)
                    }
                    None => t!("settings-filter-not-applied"),
                });
                cx.notify();
                // What it moved leaves the list on screen now, not at the next check.
                if done.is_some_and(|(done, _)| done > 0) {
                    this.owner.update(cx, |n, cx| {
                        if n.account_id == account && !n.fetching() {
                            n.refresh(cx);
                        }
                    });
                }
            })
            .ok();
        })
        .detach();
    }

    /// The dialog asking whether to delete a filter: what it matches, then what it does.
    pub(super) fn filter_delete_dialog(
        &self,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Deleting { title, detail, .. } = self.filters.deleting.clone()?;
        Some(self.question_dialog(
            t,
            Question {
                id: "delete-filter-ask",
                title: t!("quick-delete-question", name = title),
                detail: Some(detail.into()),
                confirm: t!("settings-filter-delete"),
                on_cancel: Self::cancel_delete_filter,
                on_confirm: Self::confirm_delete_filter,
            },
            cx,
        ))
    }

    fn cancel_delete_filter(&mut self, cx: &mut Context<Self>) {
        self.filters.deleting = None;
        self.dialog_closed();
        cx.notify();
    }

    fn confirm_delete_filter(&mut self, cx: &mut Context<Self>) {
        if let Some(gone) = self.filters.deleting.take() {
            self.delete_filter(gone.account, gone.id, cx);
        }
        // Its row is gone, with the button that asked.
        self.dialog_return = Some(self.stops.handle("new-filter", cx));
        self.dialog_closed();
        cx.notify();
    }

    fn delete_filter(&mut self, account: String, id: String, cx: &mut Context<Self>) {
        let n = self.owner.read(cx);
        let Some(store) = n.store_of(&account) else {
            return;
        };
        let working = n.writes.begin();
        if let Some(lists) = &mut self.filters.list {
            for list in lists.iter_mut().filter(|l| l.id == account) {
                list.list.retain(|f| f.id != id);
            }
        }
        cx.notify();
        cx.background_spawn(async move {
            let _working = working;
            if mirador_core::filters::delete(&store, &id).is_err() {
                eprintln!("mirador: could not delete a filter");
            }
        })
        .detach();
    }

    /// Settings › Filters: its list (a card per account), or the page of one filter.
    pub(super) fn filters(&mut self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some(pending) = self.owner.update(cx, |n, _| n.pending_filter.take()) {
            self.new_filter_like(pending, cx);
        }
        if self.filters.edit.is_some() {
            return self.filter_page(t, cx);
        }
        if self.filters.list.is_none() {
            self.read_filters(cx);
        }
        let mut out = Vec::new();
        let accounts: Vec<(String, String)> = self
            .owner
            .read(cx)
            .settings
            .accounts
            .iter()
            .map(|a| (a.id.clone(), a.email.clone()))
            .collect();
        let first = accounts.first().map(|(id, _)| id.clone());
        out.push(group(
            t,
            None,
            vec![row(
                t,
                &setting!(
                    Filters,
                    "new-filter",
                    "settings-filter-new",
                    "settings-filters-what",
                    keywords = [
                        "rule",
                        "rules",
                        "sort",
                        "label",
                        "folder",
                        "skip inbox",
                        "regex",
                        "pattern"
                    ],
                    available = |n| !n.settings.accounts.is_empty()
                )
                .label(),
                &t!("settings-filters-what"),
                button(t, ButtonKind::Secondary, &t!("settings-filter-new"), None)
                    .id("new-filter")
                    .a11y_button(t!("settings-filter-new"))
                    .stop(self.stops.get("new-filter", cx), t)
                    .press_soft()
                    .when(first.is_none(), |b| b.opacity(0.45))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(account) = first.clone() {
                            this.new_filter(account, "", cx);
                        }
                    })),
            )],
        ));
        let Some(lists) = &self.filters.list else {
            // Still reading: nothing yet, rather than a flash of "No filters".
            return out;
        };
        let several = accounts.len() > 1;
        let mut i = 0usize;
        let rows_of: Vec<(String, String, Vec<Filter>)> = accounts
            .iter()
            .map(|(id, email)| {
                let list = lists
                    .iter()
                    .find(|l| &l.id == id)
                    .map(|l| l.list.clone())
                    .unwrap_or_default();
                (id.clone(), email.clone(), list)
            })
            .collect();
        for (account, email, list) in rows_of {
            if list.is_empty() {
                // One account: a line saying there are none; several: only those with some.
                if !several {
                    out.push(group(
                        t,
                        None,
                        vec![note_row(
                            t,
                            &t!("settings-filters-none"),
                            &t!("settings-filters-how"),
                        )],
                    ));
                }
                continue;
            }
            let labels = self.owner.read(cx).labels_of(&account).to_vec();
            let rows = list
                .into_iter()
                .map(|filter| {
                    i += 1;
                    let (does, gone) = does_line(&filter, &labels);
                    let detail = if gone {
                        format!("{does} · {}", t!("settings-filter-gone"))
                    } else {
                        does
                    };
                    let editing = (account.clone(), filter.clone());
                    let title = matches_line(&filter);
                    let deleting = Deleting {
                        account: account.clone(),
                        id: filter.id.clone(),
                        title: title.clone(),
                        detail: detail.clone(),
                    };
                    let stop = ("delete-filter", i);
                    row(
                        t,
                        &title,
                        &detail,
                        div()
                            .flex()
                            .gap(dp(8.))
                            .child(
                                button(
                                    t,
                                    ButtonKind::Secondary,
                                    &t!("settings-filter-edit-button"),
                                    None,
                                )
                                .id(("edit-filter", i))
                                .a11y_button(t!("settings-filter-edit-button"))
                                .aria_description(title.clone())
                                .stop(self.stops.get(("edit-filter", i), cx), t)
                                .press_soft()
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        let (account, filter) = editing.clone();
                                        this.open_filter(
                                            account,
                                            Some(filter.id.clone()),
                                            filter.as_rule(),
                                            &filter,
                                            cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                button(
                                    t,
                                    ButtonKind::Secondary,
                                    &t!("settings-filter-delete"),
                                    None,
                                )
                                .id(stop)
                                .a11y_button(t!("settings-filter-delete"))
                                .aria_description(title.clone())
                                .stop(self.stops.get(stop, cx), t)
                                .press_soft()
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.filters.deleting = Some(deleting.clone());
                                        this.dialog_return = Some(this.stops.handle(stop, cx));
                                        this.pending_focus = Some(this.dialog_focus.clone());
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                })
                .collect();
            out.push(group(t, several.then_some(email.as_str()), rows));
        }
        if several && lists.iter().all(|l| l.list.is_empty()) {
            out.push(group(
                t,
                None,
                vec![note_row(
                    t,
                    &t!("settings-filters-none"),
                    &t!("settings-filters-how"),
                )],
            ));
        }
        let mut what = t!("settings-filters-when").to_string();
        if let Some(note) = &self.filters.note {
            what = format!("{note} {what}");
        }
        out.push(
            div()
                .id("filters-when")
                .role(Role::Label)
                .aria_label(what.clone())
                .px(dp(4.))
                .mt(dp(-4.))
                .child(meta(what, t.text3))
                .into_any_element(),
        );
        out
    }

    /// The page of the filter being made or edited.
    fn filter_page(&mut self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(edit) = &self.filters.edit else {
            return Vec::new();
        };
        let n = self.owner.read(cx);
        let account = edit.account.clone();
        let folders = n.has_folders(&account);
        let mut labels = n.labels_of(&account).to_vec();
        // A tag is no folder to move to.
        labels.retain(|l| !(folders && l.is_tag()));
        let (archive, read, star, trash, also) =
            (edit.archive, edit.read, edit.star, edit.trash, edit.also);
        let places = edit.places.clone();
        let new = edit.id.is_none();
        let count = edit.count;
        let error = edit.error.clone();
        let mut out = Vec::new();

        // Whose filter: picked only while making one, and only with several accounts.
        if new && self.accounts_for(AccountPick::Filter, &account, cx).len() > 1 {
            let label = t!("settings-addresses-account");
            let n = self.owner.read(cx);
            let email = n.email_of(&account).unwrap_or_default();
            let photo = n.photos.get(&account).cloned();
            let field = self
                .account_field(t, AccountPick::Filter, &email, photo.as_ref(), true, cx)
                .spoken(label.clone(), "");
            out.push(group(t, None, vec![row(t, &label, "", field)]));
        }

        // When new mail matches.
        out.extend(self.offers(t, cx));
        out.push(self.conditions(t, Side::When, cx));
        if !edit.unless.is_empty() {
            out.push(self.conditions(t, Side::Unless, cx));
        }
        out.extend(self.matched(t));

        // Do this.
        let mut rows = Vec::new();
        if !(folders && !places.is_empty()) {
            rows.push(row(
                t,
                &t!("settings-filter-archive"),
                "",
                self.edit_switch(t, "filter-archive", archive && !trash, cx, |e| {
                    e.archive = !e.archive
                }),
            ));
        }
        rows.push(row(
            t,
            &t!("settings-filter-read"),
            "",
            self.edit_switch(t, "filter-read", read, cx, |e| e.read = !e.read),
        ));
        rows.push(row(
            t,
            &t!("settings-filter-star"),
            "",
            self.edit_switch(t, "filter-star", star, cx, |e| e.star = !e.star),
        ));
        let place_label = if folders {
            t!("settings-filter-move")
        } else {
            t!("settings-filter-label")
        };
        let picks = super::labels::pick_tree(&labels, &t!("app-view-inbox"));
        let mut options: Vec<String> = vec![t!("settings-filter-place-none").to_string()];
        let mut ids: Vec<Option<String>> = vec![None];
        let mut tree = vec![OptionTree::default()];
        let at = |item: usize| picks.iter().position(|p| p.item == item).map(|i| i + 1);
        for pick in &picks {
            options.push(pick.whole.clone());
            ids.push(Some(labels[pick.item].id.clone()));
            tree.push(OptionTree {
                depth: pick.depth,
                own: if pick.inbox {
                    pick.whole.clone()
                } else {
                    pick.own.clone()
                },
                above: pick.above.iter().filter_map(|a| at(*a)).collect(),
                parent: pick.parent,
            });
        }
        // One picker per label picked, and one more to add another (a folder: one only),
        // stacked in one row.
        let shown = if folders {
            1
        } else {
            (places.len() + 1).min(PLACE_IDS.len())
        };
        let mut pickers = Vec::new();
        let mut any_gone = false;
        for (n, id) in PLACE_IDS.iter().copied().enumerate().take(shown) {
            let place = places.get(n);
            // A label or folder that is gone shows as none, and says so.
            let gone = place.is_some_and(|p| {
                !labels.is_empty() && !ids.iter().any(|id| id.as_ref() == Some(p))
            });
            let selected = place
                .and_then(|p| ids.iter().position(|id| id.as_ref() == Some(p)))
                .unwrap_or(0);
            any_gone |= gone;
            // The empty one past those picked invites another.
            let mut options = options.clone();
            if n > 0 && place.is_none() {
                options[0] = t!("settings-filter-place-more").to_string();
            }
            let option_refs: Vec<&str> = options.iter().map(String::as_str).collect();
            let ids = ids.clone();
            pickers.push(self.choice_tree(
                t,
                id,
                &place_label,
                "",
                trash,
                &option_refs,
                Some(tree.clone()),
                selected,
                cx,
                move |this, i, cx| {
                    if let Some(edit) = &mut this.filters.edit {
                        pick_place(&mut edit.places, n, ids.get(i).cloned().flatten());
                        edit.error = None;
                    }
                    cx.notify();
                },
            ));
        }
        let detail = if any_gone {
            t!("settings-filter-gone").to_string()
        } else {
            String::new()
        };
        rows.push(row(
            t,
            &place_label,
            &detail,
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(dp(6.))
                .children(pickers),
        ));
        rows.push(row(
            t,
            &t!("settings-filter-trash"),
            "",
            self.edit_switch(t, "filter-trash", trash, cx, |e| e.trash = !e.trash),
        ));
        out.push(group(t, Some(&t!("settings-filter-do")), rows));

        // Also to the ones there now, and Save.
        let also_label = match count {
            Some((n, true)) if n > 0 => {
                t!("settings-filter-also-count", count = n as i64)
            }
            _ => t!("settings-filter-also"),
        };
        out.push(group(
            t,
            None,
            vec![row(
                t,
                &also_label,
                "",
                self.edit_switch(t, "filter-also", also, cx, |e| e.also = !e.also),
            )],
        ));
        let save_label = if new {
            t!("settings-filter-create")
        } else {
            t!("settings-filter-save")
        };
        out.push(
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(dp(8.))
                .children(error.map(|why| {
                    meta(why.clone(), t.error)
                        .id("filter-error")
                        .role(Role::Alert)
                        .aria_live(gpui::Live::Assertive)
                        .aria_label(why)
                }))
                .child(
                    button(t, ButtonKind::Primary, &save_label, None)
                        .id("save-filter")
                        .a11y_button(save_label.clone())
                        .stop(self.stops.get("save-filter", cx), t)
                        .on_click(cx.listener(|this, _, _, cx| this.save_filter(cx))),
                )
                .into_any_element(),
        );
        out
    }

    /// What the messages the filter is made from offer: a click puts one in, or takes it out.
    fn offers(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let edit = self.filters.edit.as_ref()?;
        let Like { mails, offered, .. } = &edit.like;
        if offered.is_empty() {
            return None;
        }
        let is: Vec<Condition> = edit.when.iter().map(|line| line.condition(cx)).collect();
        let several = |c: &Condition, one: &dyn Fn(&str) -> SharedString| match c.values.as_slice()
        {
            [value] => one(value),
            values => t!("settings-filter-offer-several", count = values.len() as i64),
        };
        let chips: Vec<_> = offered
            .iter()
            .enumerate()
            .map(|(i, (kind, condition))| {
                let kind = *kind;
                let on = is.contains(condition);
                let what = |value: &str| -> SharedString { value.to_string().into() };
                let label = match kind {
                    Suggested::Sender => several(condition, &what),
                    Suggested::Domain => several(condition, &|value| {
                        t!("settings-filter-offer-domain", domain = value.to_string())
                    }),
                    Suggested::Subject => what(&condition.values[0]),
                    Suggested::SubjectLike => t!("settings-filter-offer-alike"),
                    Suggested::Tag => what(&condition.values[0]),
                    Suggested::SentTo => several(condition, &|value| {
                        t!("settings-filter-offer-sent-to", address = value.to_string())
                    }),
                };
                let id = ("filter-offer", i);
                let glyph = if on { "check" } else { "plus" };
                let tone = if on { t.accent_text } else { t.text3 };
                div()
                    .id(id)
                    .a11y_button(label.clone())
                    .aria_description(SharedString::from(condition_line(condition)))
                    .aria_toggled(on.into())
                    .stop(self.stops.get(id, cx).pill(), t)
                    .flex()
                    .items_center()
                    .gap(dp(6.))
                    .h(dp(28.))
                    .max_w_full()
                    .pl(dp(9.))
                    .pr(dp(12.))
                    .rounded(dp(14.))
                    .border_1()
                    .border_color(if on { t.violet } else { t.border })
                    .bg(if on { t.violet.opacity(0.12) } else { t.raised })
                    .cursor_pointer()
                    .hover(|s| s.border_color(if on { t.violet } else { t.border_strong }))
                    .press(t)
                    .text_size(dp(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().flex_none().child(icon(glyph, 12., tone)))
                    .child(div().min_w(dp(0.)).truncate().child(label))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_offer(kind, cx)))
            })
            .collect();
        let title = t!("settings-filter-offers", count = mails.len() as i64);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(group_heading(
                    &title,
                    div()
                        .pl(dp(4.))
                        .child(overline(crate::i18n::upper(&title), t.text3)),
                ))
                .child(div().flex().flex_wrap().gap(dp(6.)).children(chips))
                .into_any_element(),
        )
    }

    /// The card of the conditions, or of the exceptions: a line each, and one to add another.
    fn conditions(&self, t: &Theme, side: Side, cx: &mut Context<Self>) -> AnyElement {
        let Some(edit) = &self.filters.edit else {
            return div().into_any_element();
        };
        let lines = match side {
            Side::When => &edit.when,
            Side::Unless => &edit.unless,
        };
        let mut rows = Vec::new();
        if side == Side::When && lines.len() > 1 {
            let label = t!("settings-filter-match");
            let options = [t!("settings-filter-all"), t!("settings-filter-some")];
            let options: Vec<&str> = options.iter().map(|o| o.as_ref()).collect();
            let choice = self.choice_with(
                t,
                "filter-any",
                &label,
                &options,
                edit.any as usize,
                cx,
                |this, i, cx| {
                    if let Some(edit) = &mut this.filters.edit {
                        edit.any = i == 1;
                    }
                    this.filter_changed(cx);
                },
            );
            rows.push(row(t, &label, "", choice));
        }
        for (n, line) in lines.iter().enumerate() {
            rows.push(self.condition(t, side, n, line, cx));
        }
        let room = edit.when.len() + edit.unless.len() < rules::MAX_CONDITIONS;
        let add = |side: Side, label: SharedString, cx: &mut Context<Self>| {
            let id = side.adds();
            button(t, ButtonKind::Secondary, &label, None)
                .id(id)
                .a11y_button(label)
                .aria_disabled(!room)
                .stop(self.stops.get(id, cx), t)
                .press_soft()
                .when(!room, |b| b.opacity(0.45))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if room {
                        this.add_line(side, cx);
                    }
                }))
        };
        let mut adds = div().flex().flex_wrap().gap(dp(8.)).px(dp(16.)).py(dp(10.));
        if side == Side::When {
            adds = adds.child(add(Side::When, t!("settings-filter-add"), cx));
        }
        if side == Side::Unless || edit.unless.is_empty() {
            adds = adds.child(add(Side::Unless, t!("settings-filter-add-unless"), cx));
        }
        rows.push(adds.into_any_element());
        let title = match side {
            Side::When => t!("settings-filter-matches"),
            Side::Unless => t!("settings-filter-unless"),
        };
        group(t, Some(&title), rows)
    }

    /// One condition: its part of the message, how it is compared, and with what.
    fn condition(
        &self,
        t: &Theme,
        side: Side,
        n: usize,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Line {
            field, how, input, ..
        } = line;
        let (field, how) = (*field, *how);
        let ids = side.ids(n);
        // As wide in every line, so the fields stand under each other; narrower in a small
        // window, which leaves room to type.
        let column = |width: f32, choice: AnyElement| {
            div()
                .flex()
                .flex_col()
                .w(dp(width))
                .min_w(dp(92.))
                .child(choice)
        };
        let parts = PARTS.iter();
        let parts: Vec<SharedString> = parts
            .map(|(field, how)| part_name(*field, how.unwrap_or_default()))
            .collect();
        let parts: Vec<&str> = parts.iter().map(|part| part.as_ref()).collect();
        let is = |part: &(Field, Option<How>)| part.0 == field && part.1.is_none_or(|h| h == how);
        let at = PARTS.iter().position(is).unwrap_or(0);
        let part = self.choice_tree(
            t,
            ids.0,
            &t!("settings-filter-part"),
            "",
            false,
            &parts,
            None,
            at,
            cx,
            move |this, i, cx| {
                if let Some(edit) = &mut this.filters.edit
                    && let Some(line) = side.of(edit).get_mut(n)
                {
                    let (field, how) = PARTS[i];
                    // "Without" was said by the part it was about: it goes with that.
                    if says_how(line.field) || !field.hows().contains(&line.how) {
                        line.how = How::Has;
                    }
                    line.field = field;
                    line.how = how.unwrap_or(line.how);
                }
                this.filter_changed(cx);
            },
        );
        let hows = field.hows();
        let compared = (!says_how(field)).then(|| {
            let names: Vec<SharedString> = hows.iter().copied().map(how_name).collect();
            let names: Vec<&str> = names.iter().map(|h| h.as_ref()).collect();
            self.choice_tree(
                t,
                ids.1,
                &t!("settings-filter-how"),
                "",
                false,
                &names,
                None,
                hows.iter().position(|h| *h == how).unwrap_or(0),
                cx,
                move |this, i, cx| {
                    if let Some(edit) = &mut this.filters.edit
                        && let Some(line) = side.of(edit).get_mut(n)
                    {
                        line.how = hows[i];
                    }
                    this.filter_changed(cx);
                },
            )
        });
        // A pattern that cannot be read says so while it is typed.
        let why = (how.plain() == How::Pattern)
            .then(|| {
                let rule = Rule {
                    when: vec![line.condition(cx)],
                    ..Rule::default()
                };
                match rule.problem() {
                    Some(problem @ Problem::Pattern { .. }) => Some(problem_words(&problem)),
                    _ => None,
                }
            })
            .flatten();
        let typed = (field != Field::Attachment).then(|| {
            input.update(cx, |input, cx| {
                input.set_label(if says_how(field) {
                    part_name(field, how).to_string()
                } else {
                    format!("{} {}", field_name(field), how_name(how))
                });
                input.set_placeholder(&hint(field, how), cx);
            });
            let focus = input.read(cx).focus_handle(cx);
            super::settings_ai::field_box(t, why.is_some())
                .h(dp(30.))
                .rounded(dp(8.))
                .flex_1()
                .min_w(dp(130.))
                .when(how.plain() == How::Pattern, |d| {
                    d.font_family(crate::theme::MONO)
                })
                .child(div().w_full().child(input.clone()))
                .child(self.stops.reveal_for(&focus, 8., t))
        });
        let remove = ("filter-remove", side as usize * rules::MAX_CONDITIONS + n);
        let label = t!("settings-filter-remove");
        div()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .pl(dp(16.))
            .pr(dp(10.))
            .py(dp(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(column(if says_how(field) { 192. } else { 140. }, part))
                    .children(compared.map(|compared| column(184., compared)))
                    .children(typed)
                    .when(field == Field::Attachment, |d| d.child(div().flex_1()))
                    .child(
                        crate::ui::icon_button(t, "x")
                            .id(remove)
                            .labelled_tip(t.dark, label, "")
                            .role(Role::Button)
                            .aria_description(SharedString::from(condition_line(
                                &line.condition(cx),
                            )))
                            .stop(self.stops.get(remove, cx), t)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.remove_line(side, n, cx)),
                            ),
                    ),
            )
            .children(why.map(|why| {
                meta(why.clone(), t.error)
                    .id(("filter-why", n))
                    .role(Role::Alert)
                    .aria_live(gpui::Live::Polite)
                    .aria_label(why)
            }))
            .into_any_element()
    }

    /// Under the conditions: whether they match what the filter is made from, and how much of
    /// the mail there now.
    fn matched(&self, t: &Theme) -> Option<AnyElement> {
        let edit = self.filters.edit.as_ref()?;
        let of = edit.like.read.len();
        let fits = edit.like.fits.filter(|_| of > 0).map(|fits| {
            let says = match (fits, of) {
                (1, 1) => t!("settings-filter-fits"),
                (_, 1) => t!("settings-filter-misses"),
                _ => t!(
                    "settings-filter-fits-some",
                    fits = fits as i64,
                    count = of as i64
                ),
            };
            (says, fits == of)
        });
        let count = match edit.count {
            Some((n, false)) if n >= Effort::COUNT.most => Some(t!(
                "settings-filter-count-many",
                count = Effort::COUNT.most as i64
            )),
            Some((0, false)) => Some(t!("settings-filter-count-unsure")),
            Some((n, false)) => Some(t!("settings-filter-count-least", count = n as i64)),
            Some((n, true)) => Some(t!("settings-filter-count", count = n as i64)),
            None => None,
        };
        if fits.is_none() && count.is_none() {
            return None;
        }
        let line = |id: &'static str, says: SharedString, tone: Hsla| {
            div()
                .id(id)
                .role(Role::Label)
                .aria_live(gpui::Live::Polite)
                .aria_label(says.clone())
                .child(meta(says, tone))
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(dp(4.))
                .px(dp(4.))
                .mt(dp(-4.))
                .children(fits.map(|(says, all)| {
                    let (glyph, tone) = if all {
                        ("check", t.mint)
                    } else {
                        ("x", t.amber)
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(6.))
                        .child(icon(glyph, 12., tone))
                        .child(line("filter-fits", says, t.text2))
                }))
                .children(count.map(|says| line("filter-count", says, t.text3)))
                .into_any_element(),
        )
    }

    /// A switch on the filter's page, flipping part of what is being edited.
    fn edit_switch(
        &self,
        t: &Theme,
        id: &'static str,
        on: bool,
        cx: &mut Context<Self>,
        flip: fn(&mut Edit),
    ) -> Stateful<Div> {
        switch(t, id, on)
            .stop(self.stops.get(id, cx).tab_stop(true).round(10.5), t)
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(edit) = &mut this.filters.edit {
                    flip(edit);
                    edit.error = None;
                }
                cx.notify();
            }))
    }
}

/// The label pickers' ids: a filter adds at most this many labels.
const PLACE_IDS: [&str; 8] = [
    "filter-place",
    "filter-place-2",
    "filter-place-3",
    "filter-place-4",
    "filter-place-5",
    "filter-place-6",
    "filter-place-7",
    "filter-place-8",
];

/// Puts `picked` in picker `n`'s place (past the end: adds it); none takes that one out.
/// A label picked twice is kept once.
fn pick_place(places: &mut Vec<String>, n: usize, picked: Option<String>) {
    match picked {
        Some(id) if places.contains(&id) => {}
        Some(id) if n < places.len() => places[n] = id,
        Some(id) => places.push(id),
        None if n < places.len() => {
            places.remove(n);
        }
        None => {}
    }
}

/// The conditions' lists' ids, two a line: a line's list opens under its own field.
static LINE_IDS: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    let id = |what: &str, n: usize| -> &'static str {
        // As many as a filter has conditions, made once.
        Box::leak(format!("filter-{what}-{n}").into_boxed_str())
    };
    (0..2 * rules::MAX_CONDITIONS)
        .map(|n| (id("field", n), id("how", n)))
        .collect()
});

impl Side {
    fn ids(self, n: usize) -> (&'static str, &'static str) {
        LINE_IDS[(self as usize * rules::MAX_CONDITIONS + n).min(LINE_IDS.len() - 1)]
    }

    /// The button that adds one here.
    fn adds(self) -> &'static str {
        match self {
            Side::When => "filter-add",
            Side::Unless => "filter-add-unless",
        }
    }
}

impl Line {
    fn condition(&self, cx: &App) -> Condition {
        let typed = self.input.read(cx).text();
        Condition {
            field: self.field,
            how: self.how,
            values: if self.field == Field::Attachment {
                Vec::new()
            } else {
                values_of(self.field, self.how, &typed)
            },
        }
    }
}

/// A condition as a line of the page.
fn filter_line(condition: &Condition, dark: bool, cx: &mut Context<SettingsWindow>) -> Line {
    let t = Theme::of(dark);
    let typed = typed_of(condition);
    let input = cx.new(|cx| {
        let mut input = TextInput::new(cx, "", t.faint, t.violet);
        input.tab_moves_focus();
        input.set(typed, usize::MAX, cx);
        input
    });
    let typed = cx.subscribe(
        &input,
        |this: &mut SettingsWindow, _, event: &InputEvent, cx| match event {
            InputEvent::Enter => this.save_filter(cx),
            InputEvent::Blur => this.count_filter(cx),
            InputEvent::Changed => {
                if let Some(edit) = &mut this.filters.edit {
                    edit.error = None;
                }
                this.try_filter(cx);
                cx.notify();
            }
            _ => {}
        },
    );
    Line {
        field: condition.field,
        how: condition.how,
        input,
        _typed: typed,
    }
}

/// Why what a filter matches cannot be used, in the app's words.
fn problem_words(problem: &Problem) -> SharedString {
    match problem {
        Problem::MatchesEverything | Problem::NotASearch => t!("settings-filter-needs-match"),
        Problem::OnlyGmailKnows | Problem::TooLong => t!("settings-filter-cannot-use"),
        Problem::Pattern { why, .. } => t!("settings-filter-bad-pattern", why = why.clone()),
    }
}

/// Why a filter could not be saved, as the core said it (`filters::save`), in the
/// app's words; what it matches was looked at before (`problem_words`).
fn refusal(error: &str) -> SharedString {
    if error.contains("to do") {
        t!("settings-filter-needs-action")
    } else if error.contains("at most") {
        t!("settings-filter-too-many")
    } else {
        t!("settings-filter-not-saved")
    }
}

/// What a filter does, in a line ("Skip the inbox, mark as read, label Deliveries"), and
/// whether its label or folder is gone.
pub(in crate::app) fn does_line(filter: &Filter, labels: &[mail::Label]) -> (String, bool) {
    let name = |id: &str| labels.iter().find(|l| l.id == id).map(|l| l.name.clone());
    let mut parts: Vec<String> = Vec::new();
    let mut gone = false;
    if filter.trash {
        parts.push(t!("settings-filter-does-trash").to_string());
    }
    if filter.archive {
        parts.push(t!("settings-filter-does-archive").to_string());
    }
    if filter.read {
        parts.push(t!("settings-filter-does-read").to_string());
    }
    if filter.star {
        parts.push(t!("settings-filter-does-star").to_string());
    }
    for id in &filter.labels {
        match name(id) {
            Some(n) => parts.push(t!("settings-filter-does-label", name = n).to_string()),
            None => gone |= !labels.is_empty(),
        }
    }
    if let Some(id) = &filter.move_to {
        match name(id) {
            Some(n) => parts.push(t!("settings-filter-does-move", name = n).to_string()),
            None => gone |= !labels.is_empty(),
        }
    }
    let line = parts.join(", ");
    // Its first word starts the line.
    let mut chars = line.chars();
    let line = chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    (line, gone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_added_changed_and_taken_out_one_picker_at_a_time() {
        let mut places = Vec::new();
        pick_place(&mut places, 0, Some("A".into()));
        pick_place(&mut places, 1, Some("B".into()));
        pick_place(&mut places, 2, Some("A".into()));
        assert_eq!(places, ["A", "B"]);
        pick_place(&mut places, 0, Some("C".into()));
        pick_place(&mut places, 2, None);
        assert_eq!(places, ["C", "B"]);
        pick_place(&mut places, 0, None);
        assert_eq!(places, ["B"]);
    }

    fn condition(field: Field, how: How, values: &[&str]) -> Condition {
        Condition {
            field,
            how,
            values: values.iter().map(|v| v.to_string()).collect(),
        }
    }

    #[test]
    fn what_is_typed_is_one_value_or_several() {
        let values = |field, how, typed: &str| values_of(field, how, typed);
        assert_eq!(
            values(Field::From, How::Has, " a@x.example OR  OR b@y.example"),
            ["a@x.example", "b@y.example"]
        );
        // A search and a pattern have their own or.
        for (field, how) in [(Field::Words, How::Has), (Field::Subject, How::Pattern)] {
            assert_eq!(values(field, how, "a OR b "), ["a OR b"]);
        }
        assert!(values(Field::Subject, How::Has, "  ").is_empty());
        for condition in [
            condition(Field::From, How::Is, &["a@x.example", "b@y.example"]),
            condition(Field::Subject, How::Pattern, &["#\\d+"]),
        ] {
            let typed = typed_of(&condition);
            assert_eq!(
                values(condition.field, condition.how, &typed),
                condition.values
            );
        }
        let several = condition(Field::Body, How::Pattern, &["a|b", "c"]);
        assert_eq!(typed_of(&several), "(?:a|b)|(?:c)");
    }

    #[test]
    fn mail_from_several_starts_with_what_it_has_in_common() {
        let offers = |from: &str, subject: &str| {
            let from = mail::Person {
                name: String::new(),
                address: from.into(),
            };
            rules::suggestions(&from, &[], subject, &["me@example.com".into()])
        };
        let first = |each: &[(&str, &str)]| {
            let each = each.iter().map(|(from, subject)| offers(from, subject));
            let offered = offered_for(each.collect());
            first_offer(&offered).map(condition_line)
        };
        assert_eq!(
            first(&[("ana@shop.example", "Hi")]).as_deref(),
            Some("From is ana@shop.example")
        );
        assert_eq!(
            first(&[("ana@shop.example", "Hi"), ("ana@shop.example", "Yo")]).as_deref(),
            Some("From is ana@shop.example")
        );
        assert_eq!(
            first(&[("ana@shop.example", "Hi"), ("ben@shop.example", "Yo")]).as_deref(),
            Some("From is at shop.example")
        );
        assert_eq!(
            first(&[
                ("ana@a.example", "[ops] One"),
                ("ben@b.example", "[ops] Two")
            ])
            .as_deref(),
            Some("Subject contains [ops]")
        );
        assert_eq!(
            first(&[("ana@a.example", "Hi"), ("ben@b.example", "Yo")]).as_deref(),
            Some("From is ana@a.example or ben@b.example")
        );
        assert_eq!(first(&[("", "")]), None);
    }

    #[test]
    fn a_filter_is_said_in_words() {
        let line = |filter: &Filter| matches_line(filter);
        let search = |query: &str| Filter {
            query: query.into(),
            ..Filter::default()
        };
        assert_eq!(
            line(&search("from:a@x.example subject:invoice -draft")),
            "From contains a@x.example, Subject contains invoice, except draft"
        );
        assert_eq!(
            line(&search("before:2026/01/01 cat")),
            "before:2026-01-01 cat"
        );
        let rule = Filter {
            rule: Some(Rule {
                any: true,
                when: vec![
                    condition(Field::Body, How::Pattern, &["#\\d+"]),
                    condition(Field::Attachment, How::Has, &[]),
                ],
                unless: vec![condition(Field::Subject, How::Starts, &["Re", "Fwd"])],
            }),
            ..Filter::default()
        };
        assert_eq!(
            line(&rule),
            "Message text matches pattern #\\d+ or Has an attachment, except Subject starts with Re or Fwd"
        );
    }

    #[test]
    fn existing_mail_is_only_the_messages_that_match_and_none_of_ones_own() {
        use mirador_core::filters::{apply_to, matching};
        use mirador_core::testing::Fake;
        let fake = Fake::new("me@example.com");
        fake.add_message("t", "boss", &["INBOX"], 1);
        fake.add_message("t", "bot", &["INBOX"], 2);
        fake.add_message("t", "mine", &["SENT"], 3);
        fake.add_message("u", "bot2", &["INBOX"], 4);
        let client = fake.clone() as Arc<mail::Client>;
        let subject = Filter {
            query: "Subject".into(),
            ..Filter::default()
        };
        let found = matching(&*client, &subject, Effort::COUNT).unwrap();
        let ids = found.ids();
        assert!(ids.iter().all(|id| mail::is_message_row(id)), "{ids:?}");
        assert!(!ids.contains(&mail::message_row_id("t", "mine")));
        assert_eq!((ids.len(), counted(&found)), (3, (2, true)));
        // One message to Trash: the rest of its conversation stays.
        let filter = Filter {
            query: "from:bot".into(),
            trash: true,
            ..Filter::default()
        };
        let store = crate::store::Store::temp();
        let one = [mail::message_row_id("t", "bot")];
        assert_eq!(apply_to(&*client, &store, &filter, &one), 1);
        let kept = |message: &str| {
            let id = mail::message_row_id("t", message);
            let messages = fake.messages.lock().unwrap();
            let row = messages.iter().find(|m| m.id == id).unwrap();
            !row.labels.iter().any(|l| l == "TRASH")
        };
        assert!(kept("boss") && kept("mine") && !kept("bot"));
        // Offline: not known, which is not none.
        fake.offline
            .store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(matching(&*client, &subject, Effort::COUNT).is_err());
    }

    /// The Settings window on the page of a filter like a message of the inbox, made from
    /// its row's right-click menu.
    struct Page<'a> {
        _one: crate::app::app_tests::OneApp,
        mirador: Entity<Mirador>,
        settings: gpui::WindowHandle<SettingsWindow>,
        cx: &'a mut gpui::VisualTestContext,
    }

    impl<'a> Page<'a> {
        fn of(
            app: &'a mut gpui::TestAppContext,
            fake: &Arc<mirador_core::testing::Fake>,
            rows: &[usize],
        ) -> Page<'a> {
            use crate::app::app_tests::launched_with;
            use crate::app::menus::RowAction;
            let (_one, _, mirador, cx) = launched_with(app, std::slice::from_ref(fake));
            mirador.update(cx, |n, cx| {
                if let [row] = rows {
                    n.row_action(*row, RowAction::Filter, cx);
                } else {
                    n.picked = rows.iter().copied().collect();
                    n.filter_like_rows(rows, cx);
                }
            });
            cx.run_until_parked();
            let settings = mirador.read_with(cx, |n, _| n.settings_window);
            let settings = settings.expect("the Settings window opens");
            Page {
                _one,
                mirador,
                settings,
                cx,
            }
        }

        fn read<T>(&mut self, read: impl FnOnce(&SettingsWindow, &App) -> T) -> T {
            self.settings.read_with(self.cx, read).expect("open")
        }

        /// What the filter matches now, in words.
        fn says(&mut self) -> String {
            self.read(|s, cx| {
                matches_line(&Filter {
                    rule: Some(s.filter_rule(cx)),
                    ..Filter::default()
                })
            })
        }

        /// The control `id` focused and pressed, as from the keyboard.
        fn press(&mut self, id: impl Into<gpui::ElementId>) {
            let id = id.into();
            let focus = self.settings.update(self.cx, |s, window, cx| {
                let focus = s.stops.handle(id, cx);
                window.focus(&focus, cx);
            });
            focus.expect("open");
            self.cx.run_until_parked();
            self.keys("space");
            let up = gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse("space").expect("a key"),
            };
            let window = self.settings.into();
            let sent = self.cx.cx.update_window(window, |_, window, cx| {
                window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx);
            });
            sent.expect("open");
            self.cx.run_until_parked();
        }

        fn keys(&mut self, keys: &str) {
            self.cx.cx.simulate_keystrokes(self.settings.into(), keys);
            self.cx.run_until_parked();
        }

        /// Keys in the list a control opened, a window of its own.
        fn pick(&mut self, keys: &str) {
            let list = self.read(|s, _| s.sig_picker.expect("the list is open").into());
            self.cx.cx.simulate_keystrokes(list, keys);
            self.cx.run_until_parked();
        }

        fn types(&mut self, text: &str) {
            self.cx.cx.simulate_input(self.settings.into(), text);
            self.cx.run_until_parked();
        }

        fn change(
            &mut self,
            change: impl FnOnce(&mut SettingsWindow, &mut Context<SettingsWindow>),
        ) {
            let changed = self.settings.update(self.cx, |s, _, cx| change(s, cx));
            changed.expect("open");
            self.cx.run_until_parked();
        }

        fn error(&mut self) -> Option<SharedString> {
            self.read(|s, _| s.filters.edit.as_ref().and_then(|e| e.error.clone()))
        }

        /// How many of the messages it is made from it matches, and how many conversations.
        fn found(&mut self) -> (Option<usize>, Option<(usize, bool)>) {
            self.read(|s, _| {
                let edit = s.filters.edit.as_ref().expect("a filter's page");
                (edit.like.fits, edit.count)
            })
        }

        fn saved(&mut self) -> Vec<Filter> {
            self.mirador.read_with(self.cx, |n, _| {
                let store = n.store_of(&n.account_id).expect("its store");
                mirador_core::filters::list(&store)
            })
        }
    }

    fn fake(threads: &[(&str, &str)]) -> Arc<mirador_core::testing::Fake> {
        use mirador_core::testing::Fake;
        let fake = Fake::new("me@work.example");
        for (at, (id, subject)) in threads.iter().enumerate() {
            fake.add_message(id, id, &["INBOX"], 9_000 - at as i64);
            for rows in [&fake.messages, &fake.threads] {
                let mut rows = rows.lock().unwrap();
                rows.last_mut().unwrap().subject = subject.to_string();
            }
        }
        fake
    }

    #[test]
    fn a_filter_like_a_message_starts_with_its_sender_and_takes_what_it_offers() {
        let fake = fake(&[("shop", "Your order #1042"), ("other", "Your order #77")]);
        let mut app = gpui::TestAppContext::single();
        let mut page = Page::of(&mut app, &fake, &[0]);
        assert_eq!(page.says(), "From is shop@example.com");
        assert_eq!(page.found(), (Some(1), Some((1, true))));
        // Subjects like it beside the sender; the subject itself gives way to them.
        let offers = page.read(|s, _| {
            let offered = &s.filters.edit.as_ref().unwrap().like.offered;
            offered.iter().map(|(kind, _)| *kind).collect::<Vec<_>>()
        });
        let at = |kind| offers.iter().position(|k| *k == kind).expect("offered");
        page.press(("filter-offer", at(Suggested::Subject)));
        assert_eq!(
            page.says(),
            "From is shop@example.com, Subject contains Your order #1042"
        );
        page.press(("filter-offer", at(Suggested::SubjectLike)));
        let like = "Subject matches pattern Your order #\\d+";
        assert_eq!(page.says(), format!("From is shop@example.com, {like}"));
        // The sender out again: both orders.
        page.press(("filter-offer", at(Suggested::Sender)));
        assert_eq!(page.says(), like);
        assert_eq!(page.found(), (Some(1), Some((2, true))));
        // Nothing to do yet.
        page.press("save-filter");
        let why = page.error().expect("refused");
        assert_eq!(why, t!("settings-filter-needs-action"));
        page.press("filter-star");
        page.press("filter-also");
        page.press("save-filter");
        let saved = page.saved();
        assert_eq!(saved.len(), 1);
        assert_eq!(matches_line(&saved[0]), like);
        assert_eq!(saved[0].query, "", "no search says it");
        let starred = |id: &str| fake.labels_of(id).iter().any(|l| l == "STARRED");
        assert!(
            starred("shop") && starred("other"),
            "both are there already"
        );
    }

    #[test]
    fn a_filter_is_made_of_conditions_and_exceptions_and_opens_again_as_it_was() {
        let fake = fake(&[("shop", "Invoice 7"), ("bank", "Statement")]);
        let mut app = gpui::TestAppContext::single();
        let mut page = Page::of(&mut app, &fake, &[0]);
        page.press("filter-add");
        page.types("invoice OR receipt");
        page.change(|s, cx| {
            s.filters.edit.as_mut().unwrap().any = true;
            s.filter_changed(cx);
        });
        page.press("filter-add-unless");
        page.change(|s, cx| {
            let line = &mut s.filters.edit.as_mut().unwrap().unless[0];
            (line.field, line.how) = (Field::Body, How::Pattern);
            s.filter_changed(cx);
        });
        // Half typed: said under the field, and never saved.
        page.types("(draft");
        page.press("filter-read");
        page.press("save-filter");
        let why = page.error().expect("refused");
        assert!(why.contains("can’t be read"), "{why}");
        assert!(page.saved().is_empty());
        let input = page.read(|s, _| s.filters.edit.as_ref().unwrap().unless[0].input.clone());
        page.change(move |s, cx| {
            input.update(cx, |input, cx| input.set("draft|test".into(), 0, cx));
            s.filter_changed(cx);
        });
        assert_eq!(page.error(), None);
        page.press("save-filter");
        let words = "From is shop@example.com or Subject contains invoice or receipt, \
                     except Message text matches pattern draft|test";
        let saved = page.saved();
        assert_eq!(matches_line(&saved[0]), words);
        // Edited: the same conditions, and out with the exception and the sender.
        page.press(("edit-filter", 1usize));
        assert_eq!(page.says(), words);
        page.press(("filter-remove", rules::MAX_CONDITIONS));
        page.press(("filter-remove", 0usize));
        assert_eq!(page.says(), "Subject contains invoice or receipt");
        page.press("save-filter");
        let again = page.saved();
        assert_eq!((again.len(), &again[0].id), (1, &saved[0].id));
        // A search says this one: older versions read it too.
        assert_eq!(again[0].rule, None);
        assert_eq!(again[0].query, "subject:invoice OR subject:receipt");
        assert!(again[0].read && !again[0].star);
    }

    #[test]
    fn what_mail_must_not_have_is_picked_kept_and_shown_again() {
        let fake = fake(&[("shop", "Invoice 7"), ("bank", "Statement")]);
        let mut app = gpui::TestAppContext::single();
        let mut page = Page::of(&mut app, &fake, &[0]);
        // "Contains", then what is under it in its list: the same the other way around.
        page.change(|s, cx| {
            let line = &mut s.filters.edit.as_mut().unwrap().when[0];
            (line.field, line.how) = (Field::Subject, How::Has);
            s.filter_changed(cx);
        });
        let input = page.read(|s, _| s.filters.edit.as_ref().unwrap().when[0].input.clone());
        page.change(move |s, cx| {
            input.update(cx, |input, cx| {
                input.set("invoice OR receipt".into(), 0, cx)
            });
            s.filter_changed(cx);
        });
        assert_eq!(page.found().0, Some(1));
        page.press("filter-how-0");
        page.pick("down enter");
        let words = "Subject doesn’t contain invoice or receipt";
        assert_eq!(page.says(), words);
        assert_eq!(page.found(), (Some(0), Some((1, true))), "the bank's alone");
        page.press("filter-star");
        page.press("filter-also");
        page.press("save-filter");
        let saved = page.saved();
        assert_eq!(matches_line(&saved[0]), words);
        let starred = |id: &str| fake.labels_of(id).iter().any(|l| l == "STARRED");
        assert!(starred("bank") && !starred("shop"));
        page.press(("edit-filter", 1usize));
        assert_eq!(page.says(), words);
    }

    #[test]
    fn a_part_with_nothing_to_compare_is_there_with_it_and_without_it() {
        // Each part and way of comparing the engine has is somewhere in the lists, once.
        for field in Field::ALL {
            let parts: Vec<_> = PARTS.iter().filter(|(f, _)| *f == field).collect();
            if says_how(field) {
                let hows: Vec<How> = parts.iter().filter_map(|(_, how)| *how).collect();
                assert_eq!(hows, field.hows(), "{field:?}");
            } else {
                assert_eq!(parts, [&(field, None)]);
            }
        }
        let line = |field, how, values: &[&str]| condition_line(&condition(field, how, values));
        assert_eq!(
            line(Field::Attachment, How::HasNot, &[]),
            "Has no attachment"
        );
        assert_eq!(
            line(Field::Words, How::Has, &["ship OR sale"]),
            "ship OR sale"
        );
        assert_eq!(
            line(Field::Words, How::HasNot, &["ship OR sale"]),
            "Doesn’t have the words ship OR sale"
        );
        // Every way of comparing has words of its own.
        let names: std::collections::HashSet<_> = Field::From
            .hows()
            .iter()
            .map(|how| how_name(*how))
            .collect();
        assert_eq!(names.len(), Field::From.hows().len());
    }

    #[test]
    fn a_filter_with_nothing_to_match_is_refused() {
        let fake = fake(&[("shop", "Invoice 7")]);
        let mut app = gpui::TestAppContext::single();
        let mut page = Page::of(&mut app, &fake, &[0]);
        page.press(("filter-remove", 0usize));
        page.press("filter-star");
        page.press("save-filter");
        assert_eq!(page.error(), Some(t!("settings-filter-needs-match")));
        // One typed in the field it leaves the keys by.
        page.press("filter-add");
        page.types("example.com");
        assert_eq!(page.error(), None);
        page.keys("enter");
        assert_eq!(page.saved()[0].query, "from:example.com");
    }

    #[test]
    fn a_filter_like_several_messages_starts_with_what_they_share() {
        let fake = fake(&[("ana", "Standup"), ("ben", "Lunch"), ("cy", "Standup")]);
        let mut app = gpui::TestAppContext::single();
        let mut page = Page::of(&mut app, &fake, &[0, 1]);
        assert_eq!(page.says(), "From is at example.com");
        assert_eq!(page.found(), (Some(2), Some((3, true))));
    }

    #[test]
    fn a_filter_made_inside_a_label_puts_mail_there() {
        let fake = fake(&[]);
        let mut row = mirador_core::testing::Fake::thread("shop", &["Label_9"], 5);
        row.subject = "Order".into();
        fake.add(row);
        let deliveries = mail::Label::new("Label_9", "Deliveries");
        fake.labels.lock().unwrap().push(deliveries);
        let mut app = gpui::TestAppContext::single();
        let (_one, _, mirador, cx) =
            crate::app::app_tests::launched_with(&mut app, std::slice::from_ref(&fake));
        mirador.update(cx, |n, cx| {
            let at = n.labels.iter().position(|l| l.id == "Label_9");
            n.select_mailbox_now(View::Label(at.expect("its label")), cx)
        });
        cx.run_until_parked();
        mirador.update(cx, |n, cx| {
            n.row_action(0, crate::app::menus::RowAction::Filter, cx)
        });
        cx.run_until_parked();
        let settings = mirador
            .read_with(cx, |n, _| n.settings_window)
            .expect("open");
        let places = settings.read_with(cx, |s, _| {
            s.filters.edit.as_ref().map(|edit| edit.places.clone())
        });
        assert_eq!(places.unwrap(), Some(vec!["Label_9".to_string()]));
    }
}
