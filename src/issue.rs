//! An issue's page: what someone else changed over its title, its kind, key and summary (a click edits it), its facts
//! row — State, Assignee, Priority, Type, Epic, Sprint, each a control —, then Description (a note for an agent on a
//! paragraph, Edit in place), Sub-tasks (an empty row always last, typed into), Linked issues, Attachments and
//! Comments (yours edited or deleted, an agent's waiting for Post, the composer, ⇥ to the agent) as sections of their
//! own, Details on the right.

use crate::keep::Pending;
use crate::look;
use crate::model::{self, Attachment, Caps, Comment, Field, Issue, Link, Person, Row, Write};
use crate::page::{
    Anchor, INPUT_COMMENT, INPUT_DESC, INPUT_SUB, INPUT_TITLE, Page, PopKind, Spot, compose,
};
use crate::store::Read;
use crate::trackers::SiteExt;
use crate::wiki::{self, handle};
use artoo_plugin_sdk::branches::{BranchRoute, Branches};
use artoo_plugin_sdk::core::mr::{Mr, MrState};
use artoo_plugin_sdk::core::route::Place;
use artoo_plugin_sdk::core::textedit::TextEdit;
use artoo_plugin_sdk::gpui::{
    self, AnyElement, App, Bounds, ClickEvent, Context, Div, ExternalPaths, FontWeight,
    KeyDownEvent, ObjectFit, Pixels, Rgba, SharedString, Window, canvas, div, img, prelude::*,
};
use artoo_plugin_sdk::images::{Image, Picture, Viewer};
use artoo_plugin_sdk::kit::composer::{Compose, ComposeAct, Look, Target, Typed as Written};
use artoo_plugin_sdk::kit::hover::Hover;
use artoo_plugin_sdk::kit::{components, controls, icons, input, markdown, px, theme};
use artoo_plugin_sdk::requests::{RequestRoute, Requests};
use artoo_plugin_sdk::serde_json::{Value, json};
use artoo_plugin_sdk::shell::{MenuItem, Typed};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// The issue's key and title as text the tab selects and copies (`Frame::selecting`), by the names its selection
/// knows them by: what can be selected gets no Copy item of its own.
const KEY_TEXT: &str = "tasks-key-text";
const TITLE_TEXT: &str = "tasks-title-text";

/// The description's composer while it is edited, and the comment's (`Page::compose_tool`).
const DESC: crate::page::ComposeOf = |p| p.issue.desc.as_mut().map(|(c, _)| c);
const COMMENT: crate::page::ComposeOf = |p| p.issue.comment.as_mut();

/// The issue page's own state: what is being written or edited on it.
#[derive(Default)]
pub struct IssueState {
    /// The paragraph under the pointer: C writes a note on it.
    pub hovered_para: Option<usize>,
    /// The comment being written, and whether it goes to the agent (⇥) rather than everyone.
    pub comment: Option<Compose>,
    pub to_agent: bool,
    /// One of your comments being edited: its id, in the composer.
    pub editing: Option<String>,
    /// The description being edited, and the text it was when the editing began.
    pub desc: Option<(Compose, String)>,
    /// A save that would overwrite: who changed it and their text; the diff shown.
    pub conflict: Option<(String, String)>,
    pub compare: bool,
    /// The sub-tasks' empty row: what is typed.
    pub sub: String,
    pub sub_edit: TextEdit,
    /// The summary being edited.
    pub title: Option<(String, TextEdit)>,
    /// An agent's comment waiting, being edited: its id.
    pub pending_edit: Option<u64>,
    /// The Link popover: the relation picked (`(type, words, outward)`), what is typed, the issues found.
    pub link: Option<LinkPick>,
    /// Drawings left that go to the page's foot: the composer opened there grows as its text is laid out.
    pub to_foot: u8,
    /// Where the Link button was drawn, and the drawings left that bring it into view: L opens its card under it,
    /// wherever the page was scrolled.
    pub link_spot: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub to_link: u8,
    /// The paragraph a note or a link asked for (`agents::paragraph_route`): lit, and brought into view while the
    /// frames beside it last, since its place is known once it is drawn.
    pub at_para: Option<usize>,
    pub to_para: u8,
    pub para_spot: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The page's foot shows Activity rather than Comments.
    pub activity: bool,
    /// What the page was drawn of last, for its list's rows.
    drawn: Option<Rc<Drawn>>,
}

/// A row of an issue's page: the page is a list, so a scroll lays out what is in view alone and each row by itself.
/// Whole, in one column of nested boxes, every step of the wheel measured every comment over and over: a task of
/// sixty comments took seconds a frame (the owner, 2026-12-29: the page froze).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Changed,
    Head,
    Refused,
    Description,
    /// A text of many lines the edit screen holds, by its place among them.
    Long(usize),
    Subtasks,
    Links,
    Attachments,
    /// Comments · Activity, over what the chosen one holds.
    Tabs,
    Comment(usize),
    Pending(usize),
    Composer,
    /// A change, the latest first; the last is who made the issue.
    Change(usize),
}

/// An issue as its page draws it now, read once a drawing.
struct Drawn {
    issue: Issue,
    parts: Vec<Part>,
    /// Who a mention on it names.
    people: Named,
    long: Vec<(Field, String)>,
    pending: Vec<Pending>,
}

/// Where `old` and `new` differ, as a list's splice takes it: the rows of `old` replaced, and by how many.
fn spliced(old: &[Part], new: &[Part]) -> (std::ops::Range<usize>, usize) {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = (old[head..].iter().rev())
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (head..old.len() - tail, new.len() - tail - head)
}

pub struct LinkPick {
    pub relation: usize,
    pub words: String,
    pub edit: TextEdit,
    pub found: Read<Vec<Row>>,
    pub at: usize,
}

/// A section whose head holds more than its title. Bare on the page, as Design's issue page draws them (rounds 75
/// and 79): the head 30 high over a hairline, its rows 8 in from the column's edges, the rule as wide as the column.
fn section_with(head: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        // The rows 16 in, as they are drawn, are 8 in from the column; the head keeps to it.
        .mx(px(-8.))
        .child(
            head.flex()
                .items_center()
                .gap(px(8.))
                .mx(px(8.))
                .h(px(30.))
                .mb(px(4.))
                .border_b_1()
                .border_color(theme::island_border())
                .text_size(px(13.))
                .text_color(theme::text()),
        )
}

/// A text the edit screen holds, as Design's Acceptance criteria: its name at the lead size, no rule, the words
/// under it at the column's edge.
fn text_section(title: &str) -> Div {
    div().flex().flex_col().gap(px(8.)).child(
        div()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::text())
            .child(title.to_owned()),
    )
}

/// A section of the column beside (Design's Details, Development, Activity): its name small over its rows.
fn side_section(title: &str) -> Div {
    div().py(px(14.)).flex().flex_col().gap(px(8.)).child(
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::muted())
            .child(title.to_owned()),
    )
}

/// A control: its value and ▾, ringed while its list is open.
fn ctl(id: impl Into<SharedString>, on: bool, tip: impl Into<SharedString>) -> gpui::Stateful<Div> {
    bare_ctl(id, on).tip(tip)
}

/// The empty sub-task row's +, in a sub-task's 20 px glyph place: the words after it start where the keys do.
fn sub_mark(color: gpui::Rgba) -> Div {
    div()
        .flex_none()
        .w(px(20.))
        .flex()
        .justify_center()
        .child(icons::icon("plus").size(px(13.)).text_color(color))
}

/// A section's empty row: +, what it adds, pressed anywhere on it.
fn add_row(id: &'static str, words: &'static str) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(36.))
        .px(px(16.))
        .text_size(px(13.))
        .text_color(theme::faint())
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .child(sub_mark(theme::faint()))
        .child(div().flex_1().child(words))
}

/// How many a section holds, beside its title; nothing for none.
fn held(n: usize) -> Option<Div> {
    (n > 0).then(|| {
        div()
            .text_size(px(12.))
            .text_color(theme::muted())
            .child(n.to_string())
    })
}

/// `ctl` before its tooltip.
fn bare_ctl(id: impl Into<SharedString>, on: bool) -> gpui::Stateful<Div> {
    div()
        .id(id.into())
        .relative()
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(24.))
        .px(px(6.))
        .ml(px(-6.))
        .rounded(px(5.))
        .text_size(px(13.))
        .text_color(theme::text())
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .when(on, |d| d.border_1().border_color(theme::accent()))
}

/// A fact of the head as a pill (Design's issue page, round 75: `h.pill`), ringed while its list is open.
pub(crate) fn pill_ctl(id: impl Into<SharedString>, on: bool) -> gpui::Stateful<Div> {
    // The kit's `components::pill` (28 high, 9 in, small at medium on a faint fill in a hairline) is after the SDK
    // this plugin builds on: drawn here the same.
    div()
        .id(id.into())
        .flex_none()
        .h(px(28.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(6.))
        .bg(theme::overlay(3))
        .border_1()
        .border_color(theme::float_ring())
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::body())
        .whitespace_nowrap()
        .relative()
        .cursor_pointer()
        .hover(|s| s.bg(theme::hover()))
        .when(on, |d| d.border_color(theme::accent()))
}

/// A changed field's dot, until it is seen.
/// A field someone else changed and you have not looked at: a dot in the info hue on its chip's corner, as Design's
/// (159); the chip is `relative`.
fn dot(on: bool) -> Option<Div> {
    on.then(|| {
        div()
            .absolute()
            .top(px(-2.))
            .right(px(-2.))
            .size(px(6.))
            .rounded_full()
            .bg(theme::info())
    })
}

/// The same beside words of their own (the summary).
fn dot_beside(on: bool) -> Option<Div> {
    on.then(|| div().size(px(6.)).rounded_full().bg(theme::info()))
}

/// A value of a field as words: a name, a value, a list of them, a number, a day.
/// The people a mention names, `(as the tracker writes them, as written here)`: `accountid:5b10…` (a username on
/// Jira Server) and `Juniper.Hale`.
pub type Named = Vec<(String, String)>;

/// `md` with the mentions of people known by their names: `@accountid:5b10…` reads `@Juniper.Hale`.
fn named(md: &str, people: &Named) -> String {
    wiki::mentions_as(md, |n| {
        (people.iter())
            .find(|(t, _)| t == n)
            .map(|(_, h)| h.clone())
    })
}

/// `md` with the names mentioned as the tracker writes them, for what goes to it.
fn unnamed(md: &str, people: &Named) -> String {
    wiki::mentions_as(md, |n| {
        (people.iter())
            .find(|(_, h)| h.eq_ignore_ascii_case(n))
            .map(|(t, _)| t.clone())
    })
}

pub fn value_words(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => Some(match model::stamp(s) {
            Some(_) if s.len() == 10 => model::day_words(s),
            _ => s.clone(),
        }),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(list) => {
            let words: Vec<String> = list.iter().filter_map(value_words).collect();
            (!words.is_empty()).then(|| words.join(", "))
        }
        Value::Object(o) => ["displayName", "name", "value", "key"]
            .iter()
            .find_map(|k| o.get(*k).and_then(|x| x.as_str()).map(str::to_owned)),
    }
}

impl Page {
    pub fn issue_page(&mut self, key: String, cx: &mut Context<Self>) -> AnyElement {
        let frame = || {
            artoo_plugin_sdk::kit::island()
                .flex_1()
                .flex()
                .flex_col()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .bg(theme::editor())
        };
        let read = self.store.read(cx).issues.get(&key).cloned();
        let issue = match read {
            None | Some(Read::Reading) => {
                // Inside the page's padding, as its text is.
                return frame()
                    .px(px(20.))
                    .py(px(18.))
                    .child(controls::skeleton("tasks-issue", 10))
                    .into_any_element();
            }
            Some(Read::Failed(why)) => {
                return frame()
                    .child(look::not_read(
                        "tasks-issue-again",
                        format!("Can’t read {key}"),
                        match why == format!("No tracker has {key}") {
                            true => "No tracker here has it".into(),
                            false => why,
                        },
                        cx.listener(move |this, _, _, cx| {
                            this.store
                                .update(cx, |s, cx| s.read_issue(&key, None, true, cx))
                        }),
                    ))
                    .into_any_element();
            }
            Some(Read::Done(issue)) => issue,
        };
        // A tracker without sub-tasks (Trello) shows none.
        let caps = (self.store.read(cx).site_of(&issue.site))
            .map(|x| x.caps())
            .unwrap_or(Caps::ALL);
        // The composer opened at the comments' foot is there alone.
        if self.issue.to_foot > 0 {
            self.issue.activity = false;
        }
        let drawn = Rc::new(self.drawn_of(issue, caps, cx));
        self.lay_out(&key, &drawn);
        if self.issue.to_foot > 0 {
            self.issue.to_foot -= 1;
            self.issue_list.scroll_to_end();
            cx.notify();
        }
        if self.issue.to_para > 0 {
            self.issue.to_para -= 1;
            self.para_into_view(&drawn.parts);
            cx.notify();
        }
        if self.issue.to_link > 0 {
            self.issue.to_link -= 1;
            self.link_into_view(&drawn.parts);
            cx.notify();
        }
        let issue = &drawn.issue;
        let details = self.details(issue, cx);
        let development = self.development(issue, cx);
        let attaches = caps.attachments;
        frame()
            // A file dropped on the page is attached to the issue; on a composer, to what is written there.
            .when(attaches, |d| {
                d.drag_over::<ExternalPaths>(|s, _, _, _| s.border_color(theme::focus()))
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                        this.attach_files(paths.paths().to_vec(), cx)
                    }))
            })
            // As The Design's issue page (round 75; The Design's 160): the head and the sections bare in a column 40
            // in, which scrolls on its own; the details in a column 300 wide behind a rule at the page's right, its
            // sections between hairlines, staying where they are while the column scrolls.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div().id("tasks-issue").flex_1().min_w_0().h_full().child(
                            gpui::list(
                                self.issue_list.clone(),
                                cx.processor(|this, ix, _, cx| this.issue_part(ix, cx)),
                            )
                            .size_full(),
                        ),
                    )
                    .child({
                        let side: Vec<AnyElement> =
                            std::iter::once(details).chain(development).collect();
                        let count = side.len();
                        div()
                            .id("tasks-issue-side")
                            .w(px(300.))
                            .flex_none()
                            .overflow_y_scroll()
                            .border_l_1()
                            .border_color(theme::island_border())
                            .child(div().px(px(16.)).py(px(4.)).flex().flex_col().children(
                                side.into_iter().enumerate().map(|(ix, s)| {
                                    div()
                                        .when(ix + 1 < count, |d| {
                                            d.border_b_1().border_color(theme::island_border())
                                        })
                                        .child(s)
                                }),
                            ))
                    }),
            )
            .into_any_element()
    }

    /// What issue `issue`'s page shows now, its rows in order; `caps` what its tracker has.
    fn drawn_of(&self, issue: Issue, caps: Caps, cx: &Context<Self>) -> Drawn {
        let s = self.store.read(cx);
        let key = &issue.row.key;
        let long = match s.screens.get(key) {
            Some(Read::Done(screen)) => long_texts(screen, &issue.fields),
            _ => Vec::new(),
        };
        let pending: Vec<Pending> = (s.kept.pending.iter())
            .filter(|p| p.key == *key)
            .cloned()
            .collect();
        let mut parts = Vec::new();
        parts.extend(s.changed.contains_key(key).then_some(Part::Changed));
        parts.push(Part::Head);
        parts.extend(
            self.refused_here(key, cx)
                .is_some()
                .then_some(Part::Refused),
        );
        parts.push(Part::Description);
        parts.extend((0..long.len()).map(Part::Long));
        parts.extend(caps.subtasks.then_some(Part::Subtasks));
        // A tracker that has them shows them while the issue has none too, with their Add.
        let links = caps.links || !issue.links.is_empty() || self.issue.link.is_some();
        parts.extend(links.then_some(Part::Links));
        let files = caps.attachments || !issue.attachments.is_empty();
        parts.extend(files.then_some(Part::Attachments));
        parts.push(Part::Tabs);
        if self.issue.activity {
            parts.extend((0..=issue.history.len()).map(Part::Change));
        } else {
            parts.extend((0..issue.comments.len()).map(Part::Comment));
            parts.extend((0..pending.len()).map(Part::Pending));
            parts.extend(self.issue.editing.is_none().then_some(Part::Composer));
        }
        Drawn {
            people: self.people_of(&issue, cx),
            issue,
            parts,
            long,
            pending,
        }
    }

    /// The list told which rows came and went since the page was drawn last; another issue's starts at its top.
    fn lay_out(&mut self, key: &str, now: &Rc<Drawn>) {
        match &self.issue.drawn {
            Some(before) if before.issue.row.key == key => {
                let (old, new) = spliced(&before.parts, &now.parts);
                if !old.is_empty() || new > 0 {
                    self.issue_list.splice(old, new);
                }
            }
            _ => self.issue_list.reset(now.parts.len()),
        }
        self.issue.drawn = Some(now.clone());
    }

    /// Row `ix` of the page.
    fn issue_part(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(drawn) = self.issue.drawn.clone() else {
            return div().into_any_element();
        };
        let Some(part) = drawn.parts.get(ix).copied() else {
            return div().into_any_element();
        };
        let issue = &drawn.issue;
        let body = match part {
            Part::Changed => self.changed_line(issue, cx),
            Part::Head => Some(self.issue_head(issue, cx)),
            Part::Refused => self.refused_band(issue, cx),
            Part::Description => Some(self.description(&drawn, cx)),
            Part::Long(n) => {
                (drawn.long.get(n)).map(|(f, text)| self.long_text(&drawn, f, text, cx))
            }
            Part::Subtasks => Some(self.subtasks(issue, cx)),
            Part::Links => Some(self.links(issue, cx)),
            Part::Attachments => Some(self.attachments(issue, cx)),
            Part::Tabs => Some(self.foot_tabs(issue, cx)),
            Part::Comment(n) => (issue.comments.get(n)).map(|c| {
                match self.issue.editing.as_deref() == Some(&c.id) {
                    true => self.comment_composer(issue, cx),
                    false => self.comment(&drawn, c, cx),
                }
            }),
            Part::Pending(n) => (drawn.pending.get(n)).map(|p| self.pending(p, cx)),
            Part::Composer => Some(self.comment_composer(issue, cx)),
            Part::Change(n) => Some(self.change_row(issue, n, cx)),
        };
        // The room over a row: the page's top, a section's, a comment's, a change's.
        let over = match part {
            _ if ix == 0 => 28.,
            Part::Comment(_) | Part::Pending(_) | Part::Composer => 14.,
            Part::Change(_) => 10.,
            _ => 22.,
        };
        div()
            .w_full()
            .px(px(40.))
            .pt(px(over))
            .when(ix + 1 == drawn.parts.len(), |d| d.pb(px(28.)))
            // Its parts run up to the side panel, 40 short of it as from the page's edge, short of a very wide window
            // (the owner, 2026-12-22: The Design's 760 left a meaningless room before the panel, as on a request).
            .child(div().w_full().max_w(px(1040.)).children(body))
            .into_any_element()
    }

    /// Comments · Activity over the page's foot (the owner, 2026-12-29: Activity was a section of the panel beside).
    fn foot_tabs(&self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let activity = self.issue.activity;
        let tab = |id: &'static str,
                   name: &'static str,
                   n: Option<usize>,
                   on: bool,
                   cx: &mut Context<Self>| {
            components::tab(id, on)
                .child(components::tab_words(name, n))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.issue.activity = id == "tasks-foot-activity";
                    cx.notify();
                }))
        };
        // A pending note says so on its own card: the count is of what is posted (The Design's 170).
        let comments = Some(issue.comments.len()).filter(|n| *n > 0);
        div()
            .pb(px(6.))
            .border_b_1()
            .border_color(theme::island_border())
            .child(
                components::tabs()
                    // The chosen one's words at the column's edge.
                    .ml(px(-8.))
                    .child(tab(
                        "tasks-foot-comments",
                        "Comments",
                        comments,
                        !activity,
                        cx,
                    ))
                    .child(tab("tasks-foot-activity", "Activity", None, activity, cx)),
            )
            .into_any_element()
    }

    /// Who changed what since the issue was opened, over its title; Dismiss.
    /// A part of a snapshot's `tasks:issue=<key>&…` (`lib.rs`), on issue `key` once it is read.
    pub fn snapshot_issue_part(&mut self, key: &str, part: &str, cx: &mut Context<Self>) {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        match name {
            "changed" => {
                let (who, fields) = value.split_once(':').unwrap_or((value, "Priority"));
                let fields: Vec<String> = fields.split('+').map(str::to_owned).collect();
                let (key, who) = (key.to_owned(), who.replace('+', " "));
                self.store.update(cx, |s, cx| {
                    s.changed.insert(
                        key,
                        crate::store::Changed {
                            who,
                            unseen: fields.iter().cloned().collect(),
                            fields,
                            at: crate::store::now() - 70,
                        },
                    );
                    cx.notify();
                });
            }
            "conflict" => {
                self.edit_description(cx);
                let who = value.replace('+', " ");
                let k = key.to_owned();
                self.store.update(cx, |s, cx| {
                    s.edit_issue(&k, |i| {
                        i.description
                            .push_str(" Refunds over the remainder are refused.")
                    });
                    s.changed.insert(
                        k,
                        crate::store::Changed {
                            who,
                            fields: vec!["Description".into()],
                            at: crate::store::now() - 70,
                            unseen: Default::default(),
                        },
                    );
                    cx.notify();
                });
                if let Some((desc, _)) = self.issue.desc.as_mut() {
                    let end = desc.edit.text().trim_end().len();
                    desc.edit.go_to(end, false);
                    desc.insert(" And the remainder is refunded with the last part.");
                }
                self.save_description(cx);
            }
            "shot" => {
                self.issue.to_agent = false;
                let mut c = compose(
                    Target::Request(0),
                    "Here is the split as the ledger shows it",
                );
                let id = c.attach(std::path::PathBuf::from(value));
                c.upload_progress(id, 0.62);
                self.issue.comment = Some(c);
                self.frame.take_keyboard(INPUT_COMMENT, cx);
                self.issue.to_foot = 3;
                cx.notify();
            }
            _ => {}
        }
    }

    /// The tracker's refusal of the issue's move, under its head (Design 131): what refused what and why; the issue in
    /// the way shown from it, its row marked while the refusal stands.
    fn refused_band(&mut self, issue: &Issue, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (to, why, other) = self.refused_here(&issue.row.key, cx)?;
        let tracker = crate::trackers::tracker_of(&issue.site);
        let why = why.trim_end_matches('.').to_owned();
        Some(
            div()
                .id("tasks-refused-band")
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(36.))
                .pl(px(12.))
                .pr(px(6.))
                .mt(px(-10.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme::tint(theme::T::Danger, 22))
                .bg(theme::tint(theme::T::Danger, 8))
                .text_size(px(12.5))
                .text_color(theme::text())
                .child(
                    icons::icon("circle-slash")
                        .size(px(14.))
                        .text_color(theme::removed()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("{tracker} refused {to}: {why}.")),
                )
                .children(other.map(|o| {
                    let open = o.clone();
                    look::small_button("tasks-refused-show", "Show it")
                        .tip(format!("Open {o}"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.refusal = None;
                            this.open_issue(&open, cx);
                        }))
                }))
                .into_any_element(),
        )
    }

    fn changed_line(&mut self, issue: &Issue, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.store.read(cx);
        let c = s.changed.get(&issue.row.key)?.clone();
        if c.unseen.is_empty() {
            return None;
        }
        let key = issue.row.key.clone();
        // `the priority and the sprint`, as a sentence says them.
        let named: Vec<String> = c
            .fields
            .iter()
            .map(|f| format!("the {}", f.to_lowercase()))
            .collect();
        let fields = match named.as_slice() {
            [one] => one.clone(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
            [] => "it".into(),
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                // News, not a warning: the info hue's tint and its rule, as Design draws it (159).
                .h(px(37.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme::tint(theme::T::Info, 34))
                .bg(theme::tint(theme::T::Info, 8))
                .text_size(px(12.5))
                .text_color(theme::muted())
                .child(look::face(&c.who, false, 16.))
                .child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .child(c.who.clone()),
                        )
                        .child(format!(
                            "changed {fields}, {}",
                            artoo_plugin_sdk::kit::format::ago(c.at)
                        )),
                )
                .child(div().flex_1())
                .child(
                    look::small_button("tasks-dismiss", "Dismiss")
                        .tip("Mark as seen  esc")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let k = key.clone();
                            this.store.update(cx, |s, cx| {
                                s.changed.remove(&k);
                                cx.notify();
                            });
                        })),
                )
                .into_any_element(),
        )
    }

    /// Its kind, key and summary; the facts row.
    fn issue_head(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let r = issue.row.clone();
        let s = self.store.read(cx);
        let unseen = s
            .changed
            .get(&r.key)
            .map(|c| c.unseen.clone())
            .unwrap_or_default();
        let me = s.is_me(&issue.site, r.assignee.as_ref());
        let epic = r.epic.as_ref().map(|e| s.epic(e));
        let has_epics = epic.is_some() || s.board_info().is_some_and(|i| !i.epics.is_empty());
        // What the tracker has: a Trello card no priority, type or sprint.
        let caps = s
            .site_of(&issue.site)
            .map(|x| x.caps())
            .unwrap_or(Caps::ALL);
        let key = r.key.clone();
        let title_editing = self.issue.title.is_some();
        let typing = self.typing == Some(INPUT_TITLE);
        let title: AnyElement = match &self.issue.title {
            Some((text, edit)) => {
                let shown = text.clone();
                let field =
                    input::field(&shown, typing, "Summary", &input::Look::default(), || {
                        input::text_body(
                            &shown,
                            edit,
                            input::Look::default(),
                            Default::default(),
                            None,
                        )
                        .into_any_element()
                    });
                artoo_plugin_sdk::shell::input_box(
                    div()
                        .id("tasks-title-edit")
                        .flex_1()
                        .h(px(38.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme::focus())
                        .text_size(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(field),
                    INPUT_TITLE,
                    &self.frame,
                )
                .into_any_element()
            }
            None => div()
                .id("tasks-title")
                .flex_1()
                .min_w_0()
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .cursor_text()
                .child(markdown::body(
                    &r.summary,
                    false,
                    TITLE_TEXT,
                    None,
                    self.frame.selecting(cx),
                    cx,
                ))
                .tip("Click to edit")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    // A drag across it selects its words to copy rather than editing it.
                    if !this.selected_in(TITLE_TEXT, cx) {
                        this.edit_title(cx)
                    }
                }))
                .into_any_element(),
        };
        let _ = title_editing;
        let anchor_of = |name: &str| Anchor::Detail(name.to_owned());
        // State.
        let state = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(self.state_pill(&r, cx))
            .relative()
            .children(dot(unseen.contains("State")));
        // Assignee.
        let who_open = self.pop_at(&Anchor::Issue, PopKind::Assign);
        let k = key.clone();
        let who_tip = match &r.assignee {
            Some(p) => format!(
                "Assignee · {}  A · to me  I",
                if me { "You" } else { p.name.as_str() }
            ),
            None => "Assignee · nobody  A · to me  I".to_owned(),
        };
        let assignee = pill_ctl("tasks-ctl-who", who_open)
            .tip(who_tip)
            .child(match &r.assignee {
                Some(p) => div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(look::face(&p.name, me, 16.))
                    .child(if me { "You".to_owned() } else { p.name.clone() }),
                None => look::nobody(16.),
            })
            .relative()
            .children(dot(unseen.contains("Assignee")))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_pop(PopKind::Assign, Anchor::Issue, &k, cx)
            }))
            .children(self.pop_here(&Anchor::Issue, PopKind::Assign, cx));
        // Priority, Type, Sprint, Epic: their lists.
        let field_ctl = |this: &mut Page,
                         id: &'static str,
                         field: &'static str,
                         body: AnyElement,
                         tip: String,
                         cx: &mut Context<Page>| {
            let anchor = anchor_of(field);
            let open = this.pop_at(&anchor, PopKind::Field(field.into()));
            let k = key.clone();
            let a = anchor.clone();
            pill_ctl(id, open)
                .tip(tip)
                .child(body)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_pop(PopKind::Field(field.into()), a.clone(), &k, cx)
                }))
                .children(this.pop_here(&anchor, PopKind::Field(field.into()), cx))
        };
        let priority = field_ctl(
            self,
            "tasks-ctl-priority",
            "priority",
            match &r.priority {
                Some(p) => look::priority(p, true).into_any_element(),
                None => div()
                    .text_color(theme::faint())
                    .child("Priority")
                    .into_any_element(),
            },
            "Priority · Change".into(),
            cx,
        )
        .relative()
        .children(dot(unseen.contains("Priority")));
        // The type is the glyph before the key, as The Design's 118 draws the head: no pill of its own; a click on the
        // glyph opens its list where the tracker lets it change.
        let kind = if caps.kinds {
            let anchor = anchor_of("issuetype");
            let open = self.pop_at(&anchor, PopKind::Field("issuetype".into()));
            let (k, a) = (key.clone(), anchor.clone());
            div()
                .id("tasks-ctl-type")
                .flex_none()
                .p(px(3.))
                .rounded(px(4.))
                .cursor_pointer()
                .when(open, |s| s.bg(theme::selected()))
                .hover(|s| s.bg(theme::hover()))
                .tip(format!("{} · Change type", r.kind))
                .child(look::kind_mark(&r.kind, r.subtask))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_pop(PopKind::Field("issuetype".into()), a.clone(), &k, cx)
                }))
                .children(self.pop_here(&anchor, PopKind::Field("issuetype".into()), cx))
                .into_any_element()
        } else {
            div()
                .flex_none()
                .p(px(3.))
                .child(look::kind_mark(&r.kind, r.subtask))
                .into_any_element()
        };
        // An issue of a board without sprints is in none; of one with sprints, in none of them is the Backlog.
        let sprintless = self
            .store
            .read(cx)
            .board_info()
            .is_some_and(|i| i.sprintless);
        let no_sprint = if sprintless { "None" } else { "Backlog" };
        let sprint_field = if issue.fields.get("customfield_10020").is_some() {
            "customfield_10020"
        } else {
            "sprint"
        };
        let sprint = field_ctl(
            self,
            "tasks-ctl-sprint",
            sprint_field,
            match &r.sprint {
                // Its flag first, as Design's pill (round 75).
                Some(sp) => div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icons::icon("flag").size(px(13.)).text_color(theme::muted()))
                    .child(sp.name.clone())
                    .into_any_element(),
                None => div()
                    .text_color(theme::faint())
                    .child(no_sprint)
                    .into_any_element(),
            },
            format!(
                "Sprint · {} · Change",
                r.sprint.as_ref().map_or(no_sprint, |sp| sp.name.as_str())
            ),
            cx,
        )
        .relative()
        .children(dot(unseen.contains("Sprint")));
        let epic_ctl = has_epics.then(|| {
            let anchor = anchor_of("epic");
            let open = self.pop_at(&anchor, PopKind::Epic);
            let k = key.clone();
            let a = anchor.clone();
            let epic_title = match &epic {
                Some(e) => format!("Epic · {}", e.name),
                None => "Epic · none".to_owned(),
            };
            pill_ctl("tasks-ctl-epic", open)
                .tip_two(epic_title, "⇧E changes it")
                .child(match &epic {
                    Some(e) => div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(7.))
                                .rounded_full()
                                .bg(look::epic_color(e)),
                        )
                        .child(e.name.clone())
                        .into_any_element(),
                    None => div()
                        .text_color(theme::faint())
                        .child("Epic")
                        .into_any_element(),
                })
                .relative()
                .children(dot(unseen.contains("Epic")))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_pop(PopKind::Epic, a.clone(), &k, cx)
                }))
                .children(self.pop_here(&anchor, PopKind::Epic, cx))
        });
        let mut facts = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(state);
        if caps.priority {
            facts = facts.child(priority);
        }
        if caps.sprints {
            facts = facts.child(sprint);
        }
        if let Some(e) = epic_ctl {
            facts = facts.child(e);
        }
        facts = facts.child(assignee);
        // As Design's issue page (round 75): the kind and key on a line over the title, the facts as pills under.
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .ml(px(-3.))
                    .child(kind)
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(theme::muted())
                            .child(markdown::body(
                                &r.key,
                                false,
                                KEY_TEXT,
                                None,
                                // The page's own key: text to select, no link to itself.
                                self.frame.selecting(cx).map(|mut selecting| {
                                    selecting.find = Rc::new(|_, _| Vec::new());
                                    selecting
                                }),
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(title)
                    .children(dot_beside(unseen.contains("Summary"))),
            )
            .child(facts.mt(px(4.)))
            .into_any_element()
    }

    /// The issue's state as the head's first pill (Design round 75): its ring, its name and ▾, opening Move to.
    fn state_pill(&mut self, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let (open, refused) = self.state_open(r, &Anchor::Issue, cx);
        // A move that asks first: the pill says where it goes while its card is open (The Design's 169).
        let asking = (self.pop.as_ref())
            .filter(|p| p.kind == PopKind::Ask && p.anchor == Anchor::Issue && p.key == r.key)
            .and_then(|p| p.ask.as_ref())
            .map(|m| m.to.clone());
        let state = asking.unwrap_or_else(|| r.state.clone());
        let pill = pill_ctl(format!("st-{}-{}", Anchor::Issue.id(), r.key), open)
            .when(refused, |d| d.border_color(theme::removed()))
            .child(look::state_mark(&state, 14.))
            .child(look::display_state(&state.name).to_string())
            .child(
                icons::icon("chevron-down")
                    .size(px(11.))
                    .text_color(theme::muted()),
            )
            .tip("Move  ⌥S");
        self.state_opener(r, Anchor::Issue, pill, false, cx)
    }

    /// Whether the tab's selection holds some of text `note` (`KEY_TEXT`, `TITLE_TEXT`).
    fn selected_in(&self, note: &str, cx: &App) -> bool {
        (self.frame.selecting(cx).and_then(|s| s.current))
            .is_some_and(|sel| sel.note.as_ref() == note && sel.text().is_some())
    }

    /// Click on the title: its summary in a field, ↵ saves, esc leaves it.
    pub fn edit_title(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let text = self
            .store
            .read(cx)
            .row(&key)
            .map(|r| r.summary.clone())
            .unwrap_or_default();
        self.issue.title = Some((text.clone(), TextEdit::new(text)));
        self.frame.take_keyboard(INPUT_TITLE, cx);
        cx.notify();
    }

    pub fn title_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        let Some((text, edit)) = self.issue.title.as_mut() else {
            return Typed::Leave;
        };
        match input::edit(text, edit, &event.keystroke, cx) {
            input::Edit::Escape => {
                self.issue.title = None;
                cx.notify();
                return Typed::Leave;
            }
            input::Edit::Enter { .. } => {
                let summary = text.trim().to_owned();
                self.issue.title = None;
                if let Some(key) = self.issue_key()
                    && !summary.is_empty()
                {
                    self.set_field(&key, "summary", json!(summary), cx);
                }
                cx.notify();
                return Typed::Leave;
            }
            _ => {}
        }
        cx.notify();
        Typed::Kept
    }

    /// The description by its paragraphs, each with `+` on its edge for a note to the agent, a picture where one
    /// stands; Edit on the head (or E, or a double click) edits it in place.
    /// The people a mention on issue `key` names: its reporter, assignee and commenters, the board's assignees, you.
    fn mentionable(&self, key: &str, cx: &App) -> Named {
        let s = self.store.read(cx);
        s.issue(key)
            .map_or_else(Vec::new, |i| self.people_of(i, cx))
    }

    /// The people a mention on `issue` names, by the tracker's id.
    fn people_of(&self, issue: &Issue, cx: &App) -> Named {
        let s = self.store.read(cx);
        let cloud = s.site_of(&issue.site).is_some_and(|x| x.cloud());
        let rows = s.board_rows().into_iter().flatten();
        let people = (issue.reporter.iter())
            .chain(issue.row.assignee.iter())
            .chain(issue.comments.iter().filter_map(|c| c.author.as_ref()))
            .chain(rows.filter_map(|r| r.assignee.as_ref()))
            .chain(s.me.get(&issue.site));
        let mut out: Named = Vec::new();
        // A board's hundreds of issues name the same few people: each is looked at once.
        let mut seen = std::collections::HashSet::new();
        for p in people {
            if !seen.insert(p.id.as_str()) {
                continue;
            }
            let tracker = if cloud {
                format!("accountid:{}", p.id)
            } else {
                p.id.clone()
            };
            // You are `@you`, as The Design's comments write you (its 170).
            let me = s.me.get(&issue.site).is_some_and(|me| me.id == p.id);
            if !out.iter().any(|(t, _)| *t == tracker) {
                out.push((tracker, if me { "you".into() } else { handle(&p.name) }));
            }
        }
        out
    }

    /// `text` as markdown is written here, the issue's people named.
    fn readable(&self, key: &str, md: &str, cx: &App) -> String {
        named(md, &self.mentionable(key, cx))
    }

    /// `text` written here as the tracker takes it: wiki, the names mentioned as accounts.
    fn as_wiki(&self, key: &str, text: &str, cx: &App) -> String {
        wiki::from_markdown(&unnamed(text, &self.mentionable(key, cx)))
    }

    fn description(&mut self, drawn: &Drawn, cx: &mut Context<Self>) -> AnyElement {
        let issue = &drawn.issue;
        if self.issue.desc.is_some() {
            return self.description_editor(issue, cx);
        }
        let unseen = self
            .store
            .read(cx)
            .changed
            .get(&issue.row.key)
            .is_some_and(|c| c.unseen.contains("Description"));
        // No head, as Design's issue page (round 75): the description bare under the facts, its pencil at its corner
        // while the pointer is on it (`E` and a double-click edit it all the same), a changed one's dot beside.
        let corner = div()
            .absolute()
            .top(px(-4.))
            .right(px(-7.))
            .flex()
            .items_center()
            .gap(px(6.))
            .children(dot_beside(unseen))
            .child(
                look::square_button("tasks-desc-edit", "pencil")
                    .invisible()
                    .group_hover("desc", |s| s.visible())
                    .tip_two("Edit the description  E", "Or a double-click in it")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.edit_description(cx))),
            );
        let paras: Vec<String> = (model::paragraphs(&issue.description).iter())
            .map(|p| named(p, &drawn.people))
            .collect();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            // Each paragraph's gutter (an agent's note) hangs left of the column; the words keep to its edge.
            .ml(px(-28.))
            .pr(px(28.));
        // What is missing is the way to add it, one line each (Design round 95, T2).
        if paras.is_empty() {
            return div()
                .mx(px(-8.))
                .child(
                    add_row("tasks-desc-add", "Add a description")
                        .tip("Add a description  E")
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.edit_description(cx)),
                        ),
                )
                .into_any_element();
        }
        for (ix, para) in paras.into_iter().enumerate() {
            let n = ix + 1;
            let (key, site) = (issue.row.key.clone(), issue.site.clone());
            let on = self.note.as_ref().is_some_and(|note| matches!(&note.spot, Spot::Para { key: k, para, .. } if *k == key && *para == n));
            // Its pictures drawn where they stand, alone or among its words.
            let content = self.drawn(&para, &issue.attachments, format!("tasks-para-{n}"), cx);
            body = body.child(
                div()
                    .id(SharedString::from(format!("para-{n}")))
                    .group("para")
                    .relative()
                    .rounded(px(4.))
                    .pl(px(28.))
                    .pr(px(6.))
                    .py(px(2.))
                    .when(on || self.issue.at_para == Some(n), |d| {
                        d.bg(theme::agent_bg())
                    })
                    .when(self.issue.at_para == Some(n), |d| {
                        let spot = self.issue.para_spot.clone();
                        d.child(
                            canvas(move |b, _, _| spot.set(Some(b)), |_, _, _, _| {})
                                .absolute()
                                .size_full(),
                        )
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.issue.hovered_para = Some(n);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                        if e.click_count() > 1 {
                            this.edit_description(cx);
                        }
                    }))
                    .child(
                        div()
                            .id(SharedString::from(format!("para-add-{n}")))
                            .absolute()
                            .left(px(4.))
                            .top(px(3.))
                            .size(px(18.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(theme::agent())
                            .cursor_pointer()
                            .invisible()
                            .group_hover("para", |s| s.visible())
                            .when(on, |s| s.visible())
                            .child(
                                icons::icon("plus")
                                    .size(px(12.))
                                    // As the diff's: the page's ground on the agent's colour (the owner, 2026-12-29).
                                    .text_color(theme::base()),
                            )
                            .tip("Note for an agent on this paragraph  C")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.open_note(
                                    Spot::Para {
                                        key: key.clone(),
                                        site: site.clone(),
                                        para: n,
                                    },
                                    cx,
                                )
                            })),
                    )
                    .child(content),
            );
            if on {
                body = body.child(div().pl(px(28.)).child(self.composer(cx)));
            }
        }
        div()
            .relative()
            .group("desc")
            .text_size(px(14.))
            .child(body)
            .child(corner)
            .into_any_element()
    }

    /// A text of many lines the edit screen holds: a section after the description, read as it is.
    fn long_text(
        &mut self,
        drawn: &Drawn,
        field: &Field,
        text: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut body = div().flex().flex_col().gap(px(10.));
        for (ix, para) in model::paragraphs(text).iter().enumerate() {
            let id = format!("tasks-long-{}-{ix}", field.id);
            let words = named(para, &drawn.people);
            body = body.child(self.drawn(&words, &drawn.issue.attachments, id, cx));
        }
        text_section(&field.name).child(body).into_any_element()
    }

    /// E: the description in the composer's editor; kept on this Mac while it is open.
    pub fn edit_description(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let s = self.store.read(cx);
        let Some(issue) = s.issue(&key) else {
            return;
        };
        let base = issue.description.clone();
        let kept = s.kept.edits.get(&key).cloned();
        let text = kept.unwrap_or_else(|| self.readable(&key, &wiki::to_markdown(&base), cx));
        self.issue.desc = Some((compose(Target::Request(0), &text), base));
        self.issue.conflict = None;
        self.frame.take_keyboard(INPUT_DESC, cx);
        cx.notify();
    }

    fn description_editor(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let Some((desc, _)) = &self.issue.desc else {
            return div().into_any_element();
        };
        let page = cx.entity();
        let acts: artoo_plugin_sdk::kit::composer::ComposeActs = Rc::new(move |act, cx| {
            page.update(cx, |this, cx| {
                if matches!(act, ComposeAct::Emoji | ComposeAct::PutEmoji(_)) {
                    this.frame.take_keyboard(INPUT_DESC, cx);
                }
                if this.compose_tool(DESC, &act, cx) {
                    return this.keep_description(cx);
                }
                if let (
                    Some((c, _)),
                    ComposeAct::Place {
                        at,
                        shift,
                        clicks,
                        drag,
                        lower,
                    },
                ) = (this.issue.desc.as_mut(), act)
                {
                    c.place(at, shift, clicks, drag, lower);
                    cx.notify();
                }
            });
        });
        let conflict = self.issue.conflict.clone();
        let key_at = (self.issue_key())
            .and_then(|k| self.store.read(cx).changed.get(&k).map(|c| c.at))
            .unwrap_or_default();
        // Cancel and Save at its foot, words on outlined and filled buttons (Design round 79, B1); no mark of where
        // the edit is kept (the owner, 2026-12-21). While someone else's change waits, the buttons stand under its
        // band instead: Cancel, Take theirs, Keep mine (D2).
        let cancel = |cx: &mut Context<Self>| {
            look::button("tasks-desc-cancel", "Cancel")
                .tip("Cancel  esc")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel_description(cx)))
                .into_any_element()
        };
        let tail = match conflict {
            Some(_) => Vec::new(),
            None => vec![
                cancel(cx),
                controls::primary_button("tasks-desc-save", "Save", "⌘↵")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save_description(cx)))
                    .into_any_element(),
            ],
        };
        let look = Look {
            tone: theme::accent(),
            placeholder: "What this issue is about".into(),
            head: None,
            lead: None,
            tools: crate::page::tools(),
            tail,
            folded: false,
            focused: true,
            lines: None,
            completion: None,
            measure: div().into_any_element(),
            link_base: None,
            clip: false,
            preview: true,
        };
        // The section is the editor: its outline lit, no box of its own inside it (the owner, 2026-11-26: no
        // container in a container).
        // On the editor's colour, as the design's open description (the owner, 2026-11-26).
        let input = desc
            .render_input(look, acts, cx)
            .border_0()
            .rounded_t(px(0.))
            .rounded_b(px(7.))
            .bg(theme::editor());
        let editor = artoo_plugin_sdk::shell::input_box(
            div().id("tasks-desc-box").child(input),
            INPUT_DESC,
            &self.frame,
        );
        // Someone else's change, a band under the text in the colours of a host out of reach: who, `changed the
        // description while you were editing it, 1 min ago.`, Compare at its end (Design round 79, D2).
        let warn = conflict.map(|(who, theirs)| {
            let mine = desc.edit.text().to_owned();
            let compare = self.issue.compare;
            let ago = if key_at > 0 {
                format!(", {}", artoo_plugin_sdk::kit::format::ago(key_at))
            } else {
                String::new()
            };
            let band = div()
                .id("tasks-desc-changed")
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(40.))
                .pl(px(12.))
                .pr(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme::tint(theme::T::Warning, 22))
                .bg(theme::tint(theme::T::Warning, 8))
                .text_size(px(12.5))
                .child(
                    icons::icon("alert")
                        .flex_none()
                        .size(px(14.))
                        .text_color(theme::attention_text()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme::body())
                        .child(
                            div()
                                .flex()
                                .child(
                                    div()
                                        .flex_none()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text())
                                        .child(who.clone()),
                                )
                                .child(format!(
                                    "\u{a0}changed the description while you were editing it{ago}."
                                )),
                        ),
                )
                .child(
                    artoo_plugin_sdk::kit::components::icon_button(
                        "tasks-desc-compare",
                        "columns",
                        artoo_plugin_sdk::kit::components::Size::Inner,
                    )
                    .tip("Compare both versions")
                    .when(compare, |b| b.bg(theme::selected()))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.issue.compare = !this.issue.compare;
                        cx.notify();
                    })),
                )
                .tip_two(
                    format!("{who} changed the description"),
                    "After you started editing it; Keep mine overwrites it",
                );
            let foot = div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .child(cancel(cx))
                .child(look::button("tasks-desc-theirs", "Take theirs").on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.cancel_description(cx)),
                ))
                .child(
                    controls::primary_button("tasks-desc-save", "Keep mine", "⌘↵").on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.save_description(cx)),
                    ),
                );
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(4.))
                .pb(px(4.))
                .child(band)
                .when(compare, |d| {
                    d.child(diff_lines(&wiki::to_markdown(&theirs), &mine))
                })
                .child(foot)
        });
        let _ = issue;
        // Ringed while it is edited (Design round 79, `edit=desc`).
        div()
            .rounded(px(8.))
            .border_1()
            .border_color(theme::accent())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(4.))
                    .child(editor)
                    .children(warn),
            )
            .into_any_element()
    }

    pub fn cancel_description(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.issue_key() {
            self.store.update(cx, |s, _| {
                s.kept.edits.remove(&key);
                s.kept.write();
            });
        }
        self.issue.desc = None;
        self.issue.conflict = None;
        self.frame.leave_keyboard(INPUT_DESC, cx);
        cx.notify();
    }

    /// Save: unless someone else changed the description since the editing began (read again just now), which
    /// says so and waits for Save mine.
    pub fn save_description(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let Some((desc, base)) = &self.issue.desc else {
            return;
        };
        let text = desc.edit.text().trim().to_owned();
        let s = self.store.read(cx);
        let now = s
            .issue(&key)
            .map(|i| i.description.clone())
            .unwrap_or_default();
        if self.issue.conflict.is_none() && now != *base {
            let who = s
                .changed
                .get(&key)
                .map(|c| c.who.clone())
                .unwrap_or_else(|| "Someone".into());
            self.issue.conflict = Some((who, now));
            cx.notify();
            return;
        }
        let wiki_text = self.as_wiki(&key, &text, cx);
        let k = key.clone();
        let v = wiki_text.clone();
        self.store.update(cx, |s, cx| {
            s.kept.edits.remove(&k);
            s.kept.write();
            s.change(
                &k.clone(),
                "description",
                Write::edited(&k, json!({ "description": wiki_text })),
                move |s| s.edit_issue(&k, |i| i.description = v.clone()),
                |_, _, _| {},
                cx,
            )
        });
        self.issue.desc = None;
        self.issue.conflict = None;
        self.frame.leave_keyboard(INPUT_DESC, cx);
        cx.notify();
    }

    /// The description as it is being written, kept on this Mac until it is saved.
    fn keep_description(&mut self, cx: &mut Context<Self>) {
        let (Some((desc, _)), Some(k)) = (self.issue.desc.as_ref(), self.issue_key()) else {
            return;
        };
        let text = desc.edit.text().to_owned();
        self.store.update(cx, |s, _| {
            s.kept.edits.insert(k, text);
            s.kept.write();
        });
    }

    pub fn desc_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        if self.compose_emoji(DESC, event, cx) {
            self.keep_description(cx);
            return Typed::Kept;
        }
        let key = &event.keystroke;
        if key.modifiers.platform && key.key == "enter" {
            self.save_description(cx);
            return if self.issue.desc.is_some() {
                Typed::Kept
            } else {
                Typed::Leave
            };
        }
        if self.compose_short(DESC, key, cx) {
            self.keep_description(cx);
            return Typed::Kept;
        }
        let Some((desc, _)) = self.issue.desc.as_mut() else {
            return Typed::Leave;
        };
        let typed = desc.edit_key(key, cx);
        self.keep_description(cx);
        cx.notify();
        match typed {
            Written::Cancel => {
                self.cancel_description(cx);
                Typed::Leave
            }
            Written::Leave => Typed::Leave,
            Written::Ignored | Written::Changed => Typed::Kept,
        }
    }

    /// A picture in the words as The Design's 118 draws it (`.ishot`): its glyph and name on a framed chip, the picture
    /// itself opened whole by a click (135); ringed while it is.
    fn picture(&mut self, a: &Attachment, cx: &mut Context<Self>) -> AnyElement {
        let failed = match self.store.read(cx).images.get(&a.id) {
            Some(Read::Failed(why)) => Some(why.clone()),
            _ => None,
        };
        let shown = self.shown_whole(cx).as_deref() == Some(a.id.as_str());
        let id = a.id.clone();
        div()
            .flex()
            .child(
                div()
                    .id(SharedString::from(format!("pic-{}", a.id)))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if shown {
                        theme::accent()
                    } else {
                        theme::border()
                    })
                    .text_size(px(12.))
                    .text_color(theme::muted())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    .child(
                        icons::icon("image")
                            .size(px(16.))
                            .text_color(theme::muted()),
                    )
                    .child(a.name.clone())
                    .children(failed.map(|why| div().text_color(theme::faint()).child(why)))
                    .tip_two(a.name.clone(), "Click to open")
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.open_whole(&id, cx)),
                    ),
            )
            .into_any_element()
    }

    /// Markdown `md` as the page draws text: its words, and each picture of `attachments` named in it drawn where
    /// it stands; `id` is the words' own.
    fn drawn(
        &mut self,
        md: &str,
        attachments: &[Attachment],
        id: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let words = |md: &str, id: String, cx: &mut Context<Self>| {
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(theme::text())
                .child(markdown::body(md, true, id, None, None, cx))
                .into_any_element()
        };
        let pieces = pieces(md, attachments);
        if let [Piece::Words(md)] = pieces.as_slice() {
            return words(md, id, cx);
        }
        let mut out = div()
            .id(SharedString::from(format!("{id}-pieces")))
            .flex()
            .flex_col()
            .gap(px(8.));
        for (ix, piece) in pieces.into_iter().enumerate() {
            out = out.child(match piece {
                Piece::Words(md) => words(&md, format!("{id}-{ix}"), cx),
                Piece::Picture(a) => self.picture(&a, cx),
            });
        }
        out.into_any_element()
    }

    /// The app's image viewer, which the tab offers its parts.
    fn viewer(&self) -> Option<Rc<dyn Viewer>> {
        self.frame.services().get::<Rc<dyn Viewer>>()
    }

    /// The attachment open whole in the app's viewer, by its id.
    fn shown_whole(&self, cx: &App) -> Option<String> {
        self.viewer()?.shown(cx)
    }

    /// Picture `id` opened whole in the app's viewer, among the issue's pictures in the order the page shows them,
    /// each with who added it and when; one not read yet is left out.
    pub fn open_whole(&mut self, id: &str, cx: &mut Context<Self>) {
        let (Some(viewer), Some(key)) = (self.viewer(), self.issue_key()) else {
            return;
        };
        let s = self.store.read(cx);
        let Some(issue) = s.issue(&key) else {
            return;
        };
        let images: Vec<Image> = (page_pictures(issue).into_iter())
            .filter_map(|a| {
                let picture = s.images.get(&a.id)?.done()?.clone();
                let image = Image {
                    key: a.id.clone(),
                    name: a.name.clone(),
                    picture: Picture::Decoded(picture),
                    added: None,
                    source: None,
                };
                let image = match (&a.author, model::stamp(&a.created)) {
                    (who, Some(at)) => image.added(who.as_ref().map_or("", |p| &p.name), at),
                    (_, None) => image,
                };
                Some(match a.content.is_empty() {
                    true => image,
                    false => image.source(crate::trackers::tracker_of(&a.content), &a.content),
                })
            })
            .collect();
        if let Some(at) = images.iter().position(|i| i.key == id) {
            viewer.open(images, at, cx);
        }
    }

    /// Sub-tasks: how many done, each with its state; the empty row last, always there.
    fn subtasks(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let done = issue.subtasks.iter().filter(|s| s.state.done()).count();
        let all = issue.subtasks.len();
        let head = div()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Sub-tasks"))
            .when(all > 0, |d| {
                d.child(
                    div()
                        .id("tasks-sub-count")
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        // `1 of 3`, as Design's head (round 79), no bar.
                        .child(format!("{done} of {all}"))
                        .tip(format!("{done} of {all} sub-tasks done")),
                )
            });
        let mut list = div().flex().flex_col();
        let site = issue.site.clone();
        let me_of = |p: Option<&Person>| self.store.read(cx).is_me(&site, p);
        // Jira's sub-task list holds no one's name: who has each is the board's row of it, when read (The Design's
        // 156: each sub-task's face).
        let rows: Vec<(Row, bool)> = issue
            .subtasks
            .iter()
            .map(|s| {
                let mut s = s.clone();
                if s.assignee.is_none() {
                    s.assignee = (self.store.read(cx).row(&s.key)).and_then(|r| r.assignee.clone());
                }
                let me = me_of(s.assignee.as_ref());
                (s, me)
            })
            .collect();
        let refused_key = self.refusal.as_ref().map(|(_, k)| k.clone());
        // The sub-task in the way of the issue's own move, marked while its refusal stands (Design 131).
        let in_the_way = self
            .refused_here(&issue.row.key, cx)
            .and_then(|(_, _, o)| o);
        for (s, me) in rows {
            let key = s.key.clone();
            let bad =
                refused_key.as_deref() == Some(&s.key) || in_the_way.as_deref() == Some(&s.key);
            let open_key = key.clone();
            let face = match &s.assignee {
                Some(p) => look::face(&p.name, me, 16.).into_any_element(),
                None => look::nobody(16.).into_any_element(),
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("sub-{key}")))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(34.))
                    .px(px(16.))
                    .rounded(px(6.))
                    .when(bad, |d| {
                        d.bg(theme::tint(theme::T::Danger, 8))
                            .border_l_2()
                            .border_color(theme::removed())
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    // Its state's glyph first, a click moving it (Design round 79's sub-task rows: ring, key, title,
                    // face; no rule between them).
                    .child(self.state_ring_control(&s, Anchor::Sub(key.clone()), false, cx))
                    .child(self.issue_link("sub", &s.key, look::key(&s.key), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .text_color(theme::body())
                            .child(s.summary.clone()),
                    )
                    .child(face)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.open_issue(&open_key, cx)
                    })),
            );
        }
        list = list.child(self.new_sub_row(issue, cx));
        section_with(head).child(list).into_any_element()
    }

    /// The empty row: typed into at once (N puts the caret there); ↵ creates and keeps the caret for the next, ⇧↵
    /// opens New task with the parent, esc lets it go.
    fn new_sub_row(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let typing = self.typing == Some(INPUT_SUB);
        let shown = self.issue.sub.clone();
        if !typing && shown.is_empty() {
            return artoo_plugin_sdk::shell::input_box(
                div()
                    .id("tasks-sub-new")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(36.))
                    .px(px(16.))
                    .text_size(px(13.))
                    .text_color(theme::faint())
                    .cursor_text()
                    .hover(|s| s.bg(theme::hover()))
                    .child(sub_mark(theme::faint()))
                    .child(div().flex_1().child("Add a sub-task"))
                    .tip("Add a sub-task  N")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.start_sub(cx))),
                INPUT_SUB,
                &self.frame,
            )
            .into_any_element();
        }
        let edit = &self.issue.sub_edit;
        let field = input::field(
            &shown,
            typing,
            "Summary of the sub-task",
            &input::Look::default(),
            || {
                input::text_body(
                    &shown,
                    edit,
                    input::Look::default(),
                    Default::default(),
                    None,
                )
                .into_any_element()
            },
        );
        // The empty row as a field while it is typed into, its + before the words (Design 134): ↵ makes it, ⇧↵ opens
        // New task with its parent, esc lets it go; no keys in sight.
        artoo_plugin_sdk::shell::input_box(
            div()
                .id("tasks-sub-typed")
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(34.))
                // Its ring on the column's edge, its + where the rows' glyphs are and the words where their keys start
                // (the owner, 2026-12-22: in line with the rows above, as The Design's 134): 8 + 1 + 7 = the rows' 16.
                .mx(px(8.))
                .pl(px(7.))
                .pr(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme::focus())
                .text_size(px(13.))
                .child(sub_mark(theme::muted()))
                .child(field.flex_1())
                .tip_two(
                    "↵ creates it, ⇧↵ more fields",
                    format!("New task with Parent {}", issue.row.key),
                ),
            INPUT_SUB,
            &self.frame,
        )
        .into_any_element()
    }

    pub fn start_sub(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.issue_key() {
            let host = self
                .store
                .read(cx)
                .issue(&key)
                .map(|i| (i.site.clone(), i.row.project.clone()));
            if let Some((host, project)) = host {
                self.store
                    .update(cx, |s, cx| s.read_kinds(&host, &project, cx));
            }
        }
        self.frame.take_keyboard(INPUT_SUB, cx);
        cx.notify();
    }

    pub fn sub_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        let key = &event.keystroke;
        let edit = input::edit(&mut self.issue.sub, &mut self.issue.sub_edit, key, cx);
        match edit {
            input::Edit::Escape => {
                self.issue.sub.clear();
                self.issue.sub_edit = TextEdit::new(String::new());
                cx.notify();
                return Typed::Leave;
            }
            input::Edit::Enter { shift } => {
                let summary = self.issue.sub.trim().to_owned();
                let Some(parent) = self.issue_key() else {
                    return Typed::Leave;
                };
                if shift {
                    self.issue.sub.clear();
                    self.issue.sub_edit = TextEdit::new(String::new());
                    self.open_sheet(None, Some((parent, summary)), cx);
                    return Typed::Leave;
                }
                if !summary.is_empty() {
                    self.create_sub(&parent, &summary, cx);
                    self.issue.sub.clear();
                    self.issue.sub_edit = TextEdit::new(String::new());
                }
            }
            _ => {}
        }
        cx.notify();
        Typed::Kept
    }

    /// A sub-task of `parent` made, its summary `summary`, of the project's sub-task kind.
    fn create_sub(&mut self, parent: &str, summary: &str, cx: &mut Context<Self>) {
        let s = self.store.read(cx);
        let Some(issue) = s.issue(parent) else {
            return;
        };
        let (host, project) = (issue.site.clone(), issue.row.project.clone());
        let kind = match s.kinds.get(&(host.clone(), project.clone())) {
            Some(Read::Done(kinds)) => kinds.iter().find(|k| k.subtask).cloned(),
            _ => None,
        };
        let Some(kind) = kind else {
            self.frame
                .error(format!("{project} has no sub-task type").into(), cx);
            return;
        };
        let fields = json!({
            "project": { "key": project },
            "parent": { "key": parent },
            "summary": summary,
            "issuetype": { "id": kind.id },
        });
        let p = parent.to_owned();
        let placeholder = Row {
            key: format!("{project}-…"),
            summary: summary.to_owned(),
            kind: kind.name.clone(),
            subtask: true,
            state: crate::model::State {
                id: String::new(),
                name: "To Do".into(),
                category: "new".into(),
            },
            parent: Some(p.clone()),
            project: project.clone(),
            ..Default::default()
        };
        let frame = self.frame.clone();
        self.store.update(cx, |s, cx| {
            s.change(
                &p,
                "subtasks",
                Write::created(fields),
                |s| s.edit_issue(&p, |i| i.subtasks.push(placeholder.clone())),
                move |_, read, cx| {
                    if let Err(why) = read {
                        frame.error(why.into(), cx);
                    }
                },
                cx,
            )
        });
    }

    /// Linked issues by how they relate, each opening; Link: the relation and a search by key or words.
    /// Notes where what opens the Link popover is drawn.
    fn link_spot(&self) -> impl IntoElement + use<> {
        let spot = self.issue.link_spot.clone();
        canvas(move |b, _, _| spot.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .size_full()
    }

    fn links(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let mut groups: Vec<(String, Vec<Link>)> = Vec::new();
        for l in &issue.links {
            match groups.iter_mut().find(|(r, _)| *r == l.relation) {
                Some((_, v)) => v.push(l.clone()),
                None => groups.push((l.relation.clone(), vec![l.clone()])),
            }
        }
        let open = self.issue.link.is_some();
        let head = div()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Linked issues"),
            )
            .children(held(issue.links.len()))
            .child(div().flex_1())
            // A + alone at the head's end, as Design's (round 79); with none linked, a row of its own under it.
            .when(!issue.links.is_empty(), |d| {
                d.child(
                    div()
                        .relative()
                        .child(
                            artoo_plugin_sdk::kit::components::icon_button(
                                "tasks-link-add",
                                "plus",
                                artoo_plugin_sdk::kit::components::Size::Inner,
                            )
                            .when(open, |d| d.bg(theme::hover()))
                            .tip("Link an issue  L")
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.open_link(cx)),
                            ),
                        )
                        .child(self.link_spot()),
                )
            });
        let mut body = div().flex().flex_col().pt(px(4.));
        if issue.links.is_empty() {
            body = body.child(
                add_row("tasks-link-add", "Link an issue")
                    .relative()
                    .when(open, |d| d.bg(theme::hover()))
                    .tip("Link an issue  L")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_link(cx)))
                    .child(self.link_spot()),
            );
        }
        // A row a link, as The Design's (158): how it relates in a column of its own — red while it blocks this one —,
        // the other's state, its key and summary.
        for (_, links) in groups {
            for l in links {
                let key = l.other.key.clone();
                let blocks = l.relation == "is blocked by" && !l.other.state.done();
                body = body.child(
                    div()
                        .id(SharedString::from(format!("link-{}", l.id)))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .h(px(34.))
                        .px(px(16.))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::hover()))
                        .child(
                            div()
                                .flex_none()
                                .w(px(96.))
                                .truncate()
                                .text_size(px(12.))
                                .text_color(if blocks {
                                    theme::removed()
                                } else {
                                    theme::faint()
                                })
                                .child(l.relation.clone()),
                        )
                        .child(look::state_mark(&l.other.state, 14.))
                        .child(self.issue_link("link", &l.other.key, look::key(&l.other.key), cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.))
                                .text_color(theme::text())
                                .child(l.other.summary.clone()),
                        )
                        .tip(look::display_state(&l.other.state.name))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.open_issue(&key, cx)
                        })),
                );
            }
        }
        // Link open: a row of its own under the links, as Design's (158).
        if open {
            // Its relation's words under the rows' (16 in), the key typed under their keys (the owner, 2026-12-22).
            body = body.child(
                div()
                    .pl(px(10.))
                    .pr(px(16.))
                    .pt(px(8.))
                    .child(self.link_card(cx)),
            );
        }
        section_with(head).child(body.pb(px(6.))).into_any_element()
    }

    /// The paragraph asked for brought near the page's top.
    fn para_into_view(&self, parts: &[Part]) {
        let list = &self.issue_list;
        let Some(ix) = parts.iter().position(|p| *p == Part::Description) else {
            return;
        };
        match (list.bounds_for_item(ix)).and_then(|_| self.issue.para_spot.get()) {
            Some(b) => {
                let view = list.viewport_bounds();
                if b.top() < view.top() || b.bottom() > view.bottom() {
                    list.scroll_by(b.top() - view.top() - px(16.));
                }
            }
            None => list.scroll_to(gpui::ListOffset {
                item_ix: ix,
                offset_in_item: px(0.),
            }),
        }
    }

    /// The Link button brought near the page's top when it is out of view or its card has no room under it.
    fn link_into_view(&self, parts: &[Part]) {
        let list = &self.issue_list;
        let Some(ix) = parts.iter().position(|p| *p == Part::Links) else {
            return;
        };
        let spot = (list.bounds_for_item(ix)).and_then(|_| self.issue.link_spot.get());
        let Some(b) = spot else {
            return list.scroll_to(gpui::ListOffset {
                item_ix: ix,
                offset_in_item: px(0.),
            });
        };
        let view = list.viewport_bounds();
        if b.top() < view.top() || b.bottom() + px(280.) > view.bottom() {
            list.scroll_by(b.top() - view.top() - px(16.));
        }
    }

    /// L: the Link popover.
    pub fn open_link(&mut self, cx: &mut Context<Self>) {
        if self.issue.link.take().is_some() {
            self.frame.leave_keyboard(crate::page::INPUT_POP, cx);
            cx.notify();
            return;
        }
        let host = self
            .issue_key()
            .and_then(|k| self.store.read(cx).issue(&k).map(|i| i.site.clone()));
        if let Some(host) = host {
            self.store.update(cx, |s, cx| s.read_link_kinds(&host, cx));
        }
        self.issue.link = Some(LinkPick {
            relation: 0,
            words: String::new(),
            edit: TextEdit::new(String::new()),
            found: Read::Done(Vec::new()),
            at: 0,
        });
        self.frame.take_keyboard(crate::page::INPUT_POP, cx);
        self.issue.to_link = 3;
        cx.notify();
    }

    /// The relations to pick from: each link type's two ways, `(type, words, outward)`.
    fn relations(&self, cx: &Context<Self>) -> Vec<(String, String, bool)> {
        let s = self.store.read(cx);
        let host = self
            .issue_key()
            .and_then(|k| s.issue(&k).map(|i| i.site.clone()))
            .unwrap_or_default();
        let kinds = match s.link_kinds.get(&host) {
            Some(Read::Done(k)) => k.clone(),
            _ => Vec::new(),
        };
        // Each type's outward way first, `blocks` before `is blocked by`: Link starts on it (The Design's 158).
        let mut out = Vec::new();
        for (name, inward, outward) in kinds {
            out.push((name.clone(), outward.clone(), true));
            if outward != inward {
                out.push((name, inward, false));
            }
        }
        out
    }

    fn link_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let relations = self.relations(cx);
        let Some(link) = self.issue.link.as_ref() else {
            return div().into_any_element();
        };
        let typing = self.typing == Some(crate::page::INPUT_POP);
        let shown = link.words.clone();
        let field = input::field(
            &shown,
            typing,
            "Key or words",
            &input::Look::default(),
            || {
                input::text_body(
                    &shown,
                    &link.edit,
                    input::Look::default(),
                    Default::default(),
                    None,
                )
                .into_any_element()
            },
        );
        // The relation a drop-down beside the field, as the design has it (the owner, 2026-11-26); ⇥ steps it.
        let picked = (relations.get(link.relation))
            .map(|(_, w, _)| w.clone())
            .unwrap_or_default();
        let (me, frame, choices) = (
            cx.entity().downgrade(),
            self.frame.clone(),
            relations.clone(),
        );
        let at_now = link.relation;
        // As wide as the rows' relation column, its words where theirs start: 6 in from its edge, 10 from the card's.
        let rel = div()
            .id("tasks-link-relation")
            .flex_none()
            .w(px(100.))
            .h(px(28.))
            .pl(px(6.))
            .pr(px(6.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(4.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme::island_border())
            .text_size(px(12.))
            .text_color(theme::text())
            .cursor_pointer()
            .hover(|d| d.bg(theme::hover()))
            .child(div().min_w_0().truncate().child(picked))
            .child(
                icons::icon("chevron")
                    .size(px(12.))
                    .flex_none()
                    .text_color(theme::muted()),
            )
            .tip("The relation  ⇥")
            .on_click(move |e: &ClickEvent, _, cx| {
                let items = (choices.iter().enumerate())
                    .map(|(ix, (_, words, _))| {
                        let me = me.clone();
                        MenuItem::new(words.clone(), move |_, cx| {
                            me.update(cx, |this, cx| {
                                if let Some(l) = this.issue.link.as_mut() {
                                    l.relation = ix;
                                }
                                cx.notify();
                            })
                            .ok();
                        })
                        .checked(ix == at_now)
                    })
                    .collect();
                frame.menu(e.position(), vec![items], cx);
            });
        let mut found = div().flex().flex_col();
        match &link.found {
            Read::Reading => {
                found = found.child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .child(look::busy("link-searching", "Searching…")),
                )
            }
            Read::Failed(why) => {
                found = found.child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(why.clone()),
                )
            }
            Read::Done(rows) => {
                for (ix, r) in rows.iter().enumerate() {
                    let other = r.key.clone();
                    found = found.child(
                        div()
                            .id(SharedString::from(format!("link-found-{ix}")))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(5.))
                            .cursor_pointer()
                            .when(ix == link.at, |d| d.bg(theme::selected()))
                            .hover(|s| s.bg(theme::hover()))
                            .child(look::state_mark(&r.state, 12.))
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(64.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child(r.key.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(theme::body())
                                    .child(r.summary.clone()),
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.make_link(&other, cx)
                            })),
                    );
                }
            }
        }
        // The issues found drop under the field, over the page (Design 158).
        let has_found = matches!(&link.found, Read::Done(r) if !r.is_empty())
            || !matches!(&link.found, Read::Done(_));
        let picked_key = match &link.found {
            Read::Done(rows) => rows.get(link.at).map(|r| r.key.clone()),
            _ => None,
        };
        let results = (has_found && !shown.trim().is_empty()).then(|| {
            crate::pop::anchored_under(
                found
                    .id("tasks-link-found")
                    .w(px(460.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .bg(theme::floating())
                    .border_1()
                    .border_color(theme::island_border())
                    .shadow_lg()
                    .occlude()
                    .into_any_element(),
            )
        });
        let link_button = controls::primary_button("tasks-link-make", "Link", "↵")
            .when(picked_key.is_none(), |d| d.opacity(0.5))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(k) = picked_key.clone() {
                    this.make_link(&k, cx)
                }
            }));
        div()
            .id("tasks-link")
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.issue.link = None;
                this.frame.leave_keyboard(crate::page::INPUT_POP, cx);
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(rel)
                    .child(
                        div().relative().flex_1().min_w_0().children(results).child(
                            artoo_plugin_sdk::shell::input_box(
                                div()
                                    .id("tasks-link-field")
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(28.))
                                    .px(px(8.))
                                    .flex()
                                    .items_center()
                                    // The glyph where the rows' state marks are, the words where their keys start.
                                    .gap(px(10.))
                                    .rounded(px(6.))
                                    .bg(theme::base())
                                    .border_1()
                                    .border_color(if typing {
                                        theme::focus()
                                    } else {
                                        theme::island_border()
                                    })
                                    .text_size(px(12.))
                                    .child(
                                        div().w(px(14.)).flex_none().flex().justify_center().child(
                                            icons::icon("search")
                                                .size(px(12.))
                                                .text_color(theme::faint()),
                                        ),
                                    )
                                    .child(field),
                                crate::page::INPUT_POP,
                                &self.frame,
                            ),
                        ),
                    ),
            )
            .child(link_button)
            .into_any_element()
    }

    /// A key while the Link popover has the keyboard.
    pub fn link_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        let key = &event.keystroke;
        let Some(link) = self.issue.link.as_mut() else {
            return Typed::Leave;
        };
        match key.key.as_str() {
            "up" | "down" => {
                let n = match &link.found {
                    Read::Done(r) => r.len(),
                    _ => 0,
                };
                link.at = if key.key == "down" {
                    (link.at + 1).min(n.saturating_sub(1))
                } else {
                    link.at.saturating_sub(1)
                };
                cx.notify();
                return Typed::Kept;
            }
            "tab" => {
                let n = self.relations(cx).len().max(1);
                if let Some(l) = self.issue.link.as_mut() {
                    l.relation = if key.modifiers.shift {
                        (l.relation + n - 1) % n
                    } else {
                        (l.relation + 1) % n
                    };
                }
                cx.notify();
                return Typed::Kept;
            }
            _ => {}
        }
        match input::edit(&mut link.words, &mut link.edit, key, cx) {
            input::Edit::Escape => {
                self.issue.link = None;
                cx.notify();
                return Typed::Leave;
            }
            input::Edit::Enter { .. } => {
                let picked = match &link.found {
                    Read::Done(rows) => rows.get(link.at).map(|r| r.key.clone()),
                    _ => None,
                };
                let typed = link.words.trim().to_uppercase();
                let other = picked.or_else(|| typed.split_once('-').is_some().then_some(typed));
                if let Some(other) = other {
                    self.make_link(&other, cx);
                }
                return Typed::Leave;
            }
            input::Edit::Changed => self.search_links(cx),
            _ => {}
        }
        cx.notify();
        Typed::Kept
    }

    /// What is typed in Link searched: a key alone, else the words in summaries.
    fn search_links(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self.issue.link.as_mut() else {
            return;
        };
        let words = link.words.trim().to_owned();
        if words.len() < 2 {
            link.found = Read::Done(Vec::new());
            return;
        }
        link.found = Read::Reading;
        link.at = 0;
        let Some(site) = self
            .issue_key()
            .and_then(|k| self.store.read(cx).site_for(&k))
        else {
            return;
        };
        let asked = words.to_owned();
        let task = cx.background_spawn(async move { model::find(&site, &asked, 8) });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            this.update(cx, |p, cx| {
                // Not the issue itself, nor one it is linked to already.
                let here = p.issue_key();
                let linked: Vec<String> = (here.as_ref())
                    .and_then(|k| p.store.read(cx).issue(k))
                    .map(|i| i.links.iter().map(|l| l.other.key.clone()).collect())
                    .unwrap_or_default();
                if let Some(l) = p.issue.link.as_mut()
                    && l.words.trim() == words
                {
                    l.found = match found {
                        Ok(rows) => Read::Done(
                            rows.into_iter()
                                .filter(|r| {
                                    Some(&r.key) != here.as_ref() && !linked.contains(&r.key)
                                })
                                .collect(),
                        ),
                        Err(why) => Read::Failed(why),
                    };
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The issue on screen linked to `other` as the relation picked says.
    fn make_link(&mut self, other: &str, cx: &mut Context<Self>) {
        let relations = self.relations(cx);
        let Some(link) = self.issue.link.take() else {
            return;
        };
        self.frame.leave_keyboard(crate::page::INPUT_POP, cx);
        let Some(key) = self.issue_key() else {
            return;
        };
        let Some((kind, words, outward)) = relations.get(link.relation).cloned() else {
            return;
        };
        // "from blocks to": this issue is the outward one when the relation read from it is the outward words.
        let write = if outward {
            Write::linked(&kind, &key, other)
        } else {
            Write::linked(&kind, other, &key)
        };
        let brief = self.store.read(cx).row(other).map(|r| model::Brief {
            key: r.key.clone(),
            summary: r.summary.clone(),
            kind: r.kind.clone(),
            state: r.state.clone(),
        });
        let brief = brief.unwrap_or(model::Brief {
            key: other.to_owned(),
            ..Default::default()
        });
        let k = key.clone();
        self.store.update(cx, |s, cx| {
            s.change(
                &k.clone(),
                "links",
                write,
                |s| {
                    s.edit_issue(&k, |i| {
                        i.links.push(Link {
                            id: String::new(),
                            kind: kind.clone(),
                            relation: words.clone(),
                            other: brief.clone(),
                        })
                    })
                },
                |_, _, _| {},
                cx,
            )
        });
        cx.notify();
    }

    /// Attachments: pictures as tiles, the rest as rows; + Add.
    fn attachments(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let head = div()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Attachments"))
            .children(held(issue.attachments.len()));
        if issue.attachments.is_empty() {
            let add = add_row("tasks-attach", "Add a file")
                .tip_two("Add a file", "Or drop one on the page")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_attachment(cx)));
            return section_with(head).child(add).into_any_element();
        }
        let open = self.shown_whole(cx);
        let size = |a: &Attachment| artoo_plugin_sdk::kit::format::bytes(a.size as usize);
        // As Design's (157, redrawn 2026-12-10): a tile each, one size — a picture's look or a file's glyph and kind
        // over its name and size — and Add a tile of the same size last.
        let tile = |id: SharedString, on: bool| {
            div()
                .id(id)
                .w(px(148.))
                .h(px(118.))
                .flex()
                .flex_col()
                .rounded(px(8.))
                .overflow_hidden()
                .bg(theme::card())
                .border_1()
                .border_color(if on {
                    theme::accent()
                } else {
                    theme::island_border()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()))
        };
        let words = |a: &Attachment| {
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .px(px(8.))
                .pt(px(6.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme::body())
                        .child(a.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme::faint())
                        .child(size(a)),
                )
        };
        let mut tiles = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(8.))
            .px(px(16.))
            .py(px(4.));
        for a in &issue.attachments {
            let shown = open.as_deref() == Some(a.id.as_str());
            let face = if a.image() {
                let image = self.store.read(cx).images.get(&a.id).cloned();
                div()
                    .h(px(72.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme::overlay(3))
                    .child(match image.and_then(|i| i.done().cloned()) {
                        Some(i) => img(i)
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                        None => icons::icon("image")
                            .size(px(16.))
                            .text_color(theme::faint())
                            .into_any_element(),
                    })
            } else {
                let kind = (a.name.rsplit_once('.'))
                    .map(|(_, e)| e.to_uppercase())
                    .unwrap_or_default();
                div()
                    .h(px(72.))
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.))
                    .bg(theme::overlay(3))
                    .child(icons::icon("file").size(px(18.)).text_color(theme::muted()))
                    .child(
                        div()
                            .text_size(px(8.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::faint())
                            .child(kind),
                    )
            };
            let id = a.id.clone();
            let url = a.content.clone();
            let picture = a.image();
            tiles = tiles.child(
                tile(SharedString::from(format!("tile-{}", a.id)), shown)
                    .child(face)
                    .child(words(a))
                    .tip(a.name.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if picture {
                            this.open_whole(&id, cx)
                        } else {
                            cx.open_url(&url)
                        }
                    })),
            );
        }
        tiles = tiles.child(
            tile("tasks-attach".into(), false)
                .items_center()
                .justify_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(icons::icon("plus").size(px(14.)).text_color(theme::muted()))
                .child("Add")
                // ⇧⌘A is the Agents window's while nothing is typed; a comment being written takes it.
                .tip_two("Add a file", "Or drop one on the page")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_attachment(cx))),
        );
        section_with(head).child(tiles).into_any_element()
    }

    /// + Add: files picked and attached.
    pub fn pick_attachment(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            this.update(cx, |p, cx| p.attach_files(paths, cx)).ok();
        })
        .detach();
    }

    /// Files `paths` attached to the issue on screen, one after another; then it is read again, or the first
    /// refusal is said.
    pub fn attach_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let Some(site) = self.store.read(cx).site_for(&key) else {
            return;
        };
        let files: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        if files.is_empty() {
            return;
        }
        let frame = self.frame.clone();
        cx.spawn(async move |this, cx| {
            let sent = cx
                .background_spawn(async move {
                    (files.iter()).try_for_each(|file| model::attach(&site, &key, file).map(drop))
                })
                .await;
            this.update(cx, |p, cx| {
                match sent {
                    Ok(()) => p.read_again(cx),
                    Err(why) => frame.error(why.into(), cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A comment with who and when, yours with Edit and Delete, others' with Reply.
    fn comment(&mut self, drawn: &Drawn, c: &Comment, cx: &mut Context<Self>) -> AnyElement {
        let issue = &drawn.issue;
        let s = self.store.read(cx);
        let mine = s.is_me(&issue.site, c.author.as_ref());
        let who = c
            .author
            .as_ref()
            .map_or("Someone".to_owned(), |p| p.name.clone());
        let edited = !c.updated.is_empty() && c.updated != c.created;
        let body = named(&wiki::to_markdown(c.body.trim()), &drawn.people);
        let (id, id2) = (c.id.clone(), c.id.clone());
        let mention = c.author.clone();
        let acts = if mine {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .invisible()
                .group_hover("cmt", |s| s.visible())
                .child(
                    div()
                        .id(SharedString::from(format!("cmt-edit-{}", c.id)))
                        .cursor_pointer()
                        .child(
                            icons::icon("pencil")
                                .size(px(13.))
                                .text_color(theme::muted()),
                        )
                        .tip("Edit  E")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.edit_comment(&id, cx)
                        })),
                )
                .child(
                    // A trash is the danger's: its colour on its tint (the owner, 2026-11-27).
                    crate::look::square_button(format!("cmt-del-{}", c.id), "trash")
                        .size(px(22.))
                        .tip("Delete")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.delete_comment(&id2, cx)
                        })),
                )
        } else {
            div()
                .flex()
                .invisible()
                .group_hover("cmt", |s| s.visible())
                .child(
                    div()
                        .id(SharedString::from(format!("cmt-reply-{}", c.id)))
                        .cursor_pointer()
                        .child(
                            icons::icon("corner-left-up")
                                .size(px(13.))
                                .text_color(theme::muted()),
                        )
                        .tip("Reply  R")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.reply_to(mention.clone(), cx)
                        })),
                )
        };
        div()
            .group("cmt")
            .flex()
            .gap(px(10.))
            // The Design's small face (`.av.sm`, 18).
            .child(look::face(&who, mine, 18.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child(if mine { "You".to_owned() } else { who.clone() }),
                            )
                            .child(
                                div()
                                    .text_color(theme::faint())
                                    .child(short_when(&c.created)),
                            )
                            .when(edited, |d| {
                                d.child(div().text_color(theme::faint()).child("· edited"))
                            })
                            .child(div().flex_1())
                            .child(acts),
                    )
                    .child(self.drawn(
                        &body,
                        &issue.attachments,
                        format!("tasks-comment-{}", c.id),
                        cx,
                    )),
            )
            .into_any_element()
    }

    /// An agent's comment for the issue: pending, seen by you alone until you post it; Edit, Discard, Post ⌘↵.
    fn pending(&mut self, p: &Pending, cx: &mut Context<Self>) -> AnyElement {
        let (id, id2, id3) = (p.id, p.id, p.id);
        // Design's waiting comment (170): the agent's mark and name, a tag that says it waits for you and only you see
        // it, when; its words; Post first, then Edit and Discard, at the left.
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(theme::agent_bg())
            .border_1()
            .border_color(look::tint(theme::agent(), 0.4))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(
                        div()
                            .size(px(16.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(look::tint(theme::agent(), 0.25))
                            .child(icons::icon("bot").size(px(11.)).text_color(theme::agent())),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child(p.agent.clone()),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("pend-tag-{}", p.id)))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(4.))
                            .bg(look::tint(theme::agent(), 0.15))
                            .text_color(theme::agent())
                            .text_size(px(11.))
                            .child(icons::icon("lock").size(px(10.)).text_color(theme::agent()))
                            .child("Waiting for you")
                            .tip(format!(
                                "Written by {}: only you see it until you post it",
                                p.agent
                            )),
                    )
                    .child(
                        div()
                            .text_color(theme::faint())
                            .child(artoo_plugin_sdk::kit::format::short_ago(p.at)),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(theme::text())
                    .child(markdown::body(
                        &self.readable(&p.key, &p.body, cx),
                        true,
                        format!("tasks-pending-{}", p.id),
                        None,
                        None,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        controls::primary_button("pend-post", "Post", "⌘↵")
                            .tip("Post to Jira  ⌘↵")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.post_pending(id3, cx)
                            })),
                    )
                    .child(
                        look::button(SharedString::from(format!("pend-edit-{id}")), "Edit")
                            .tip("Edit  E")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.edit_pending(id, cx)
                            })),
                    )
                    .child(
                        look::button(SharedString::from(format!("pend-discard-{id2}")), "Discard")
                            .tip("Discard  ⌫")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.discard_pending(id2, cx)
                            })),
                    ),
            )
            .into_any_element()
    }

    fn edit_pending(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(p) = self
            .store
            .read(cx)
            .kept
            .pending
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            return;
        };
        self.issue.pending_edit = Some(id);
        self.issue.to_agent = false;
        let body = self.readable(&p.key, &p.body, cx);
        self.issue.comment = Some(compose(Target::Request(0), &body));
        self.frame.take_keyboard(INPUT_COMMENT, cx);
        self.issue.to_foot = 3;
        cx.notify();
    }

    fn discard_pending(&mut self, id: u64, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            s.kept.pending.retain(|p| p.id != id);
            s.kept.write();
            cx.notify();
        });
    }

    /// An agent's comment posted to the tracker as it stands.
    fn post_pending(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(p) = self
            .store
            .read(cx)
            .kept
            .pending
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            return;
        };
        self.discard_pending(id, cx);
        self.post_comment(&p.key, &p.body, cx);
    }

    /// Body `text` posted on issue `key` as you.
    fn post_comment(&mut self, key: &str, text: &str, cx: &mut Context<Self>) {
        let body = self.as_wiki(key, text, cx);
        let k = key.to_owned();
        let s = self.store.read(cx);
        let host = s.issue(key).map(|i| i.site.clone()).unwrap_or_default();
        let me = s.me.get(&host).cloned();
        let b = body.clone();
        let frame = self.frame.clone();
        self.store.update(cx, |s, cx| {
            s.change(
                &k.clone(),
                "comments",
                Write::commented(&k, &body),
                move |s| {
                    let now = chrono_like_now();
                    s.edit_issue(&k, |i| {
                        i.comments.push(Comment {
                            id: String::new(),
                            author: me.clone(),
                            created: now.clone(),
                            updated: now.clone(),
                            body: b.clone(),
                        })
                    });
                    s.edit_row(&k, |r| r.comments += 1);
                },
                move |_, read, cx| {
                    if let Err(why) = read {
                        frame.error(why.into(), cx);
                    }
                },
                cx,
            )
        });
    }

    fn edit_comment(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let body = self.store.read(cx).issue(&key).and_then(|i| {
            i.comments
                .iter()
                .find(|c| c.id == id)
                .map(|c| wiki::to_markdown(&c.body))
        });
        let body = body.map(|b| self.readable(&key, &b, cx));
        self.issue.editing = Some(id.to_owned());
        self.issue.to_agent = false;
        self.issue.comment = Some(compose(Target::Request(0), &body.unwrap_or_default()));
        self.frame.take_keyboard(INPUT_COMMENT, cx);
        self.issue.to_foot = 3;
        cx.notify();
    }

    fn delete_comment(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let (k, cid) = (key.clone(), id.to_owned());
        self.store.update(cx, |s, cx| {
            s.change(
                &k.clone(),
                "comments",
                Write::comment_deleted(&k, &cid),
                |s| {
                    s.edit_issue(&k, |i| i.comments.retain(|c| c.id != cid));
                    s.edit_row(&k, |r| r.comments = r.comments.saturating_sub(1));
                },
                |_, _, _| {},
                cx,
            )
        });
    }

    /// R: a reply to the last comment someone else wrote.
    pub fn key_reply(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let s = self.store.read(cx);
        let Some(issue) = s.issue(&key) else {
            return;
        };
        let who = (issue.comments.iter().rev())
            .find(|c| !s.is_me(&issue.site, c.author.as_ref()))
            .and_then(|c| c.author.clone());
        self.reply_to(who, cx);
    }

    /// R on someone's comment: the composer, mentioning them.
    fn reply_to(&mut self, who: Option<Person>, cx: &mut Context<Self>) {
        let mention = who
            .map(|p| format!("@{} ", handle(&p.name)))
            .unwrap_or_default();
        self.issue.editing = None;
        self.issue.to_agent = false;
        self.issue.comment = Some(compose(Target::Request(0), &mention));
        self.frame.take_keyboard(INPUT_COMMENT, cx);
        // The composer is at the comments' foot: the page goes there.
        self.issue.to_foot = 3;
        cx.notify();
    }

    /// The composer at the comments' foot: To: Everyone on the issue, or (⇥) your agent; Comment ⌘↵.
    fn comment_composer(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let agent = self.issue.to_agent;
        let editing = self.issue.editing.is_some() || self.issue.pending_edit.is_some();
        let key = issue.row.key.clone();
        if self.issue.comment.is_none() {
            // At rest, as Design's quiet composer (`.qcomp`): your face, the hint, who reads it at the end.
            return artoo_plugin_sdk::shell::input_box(
                div()
                    .id("tasks-comment-rest")
                    .h(px(44.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::island_border())
                    .bg(theme::overlay(2))
                    .text_size(px(13.))
                    .text_color(theme::muted())
                    .cursor_text()
                    .child(look::face("you", true, 18.))
                    .child("Leave a comment…")
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(12.))
                            .child(
                                icons::icon(if agent { "bot" } else { "users" })
                                    .size(px(13.))
                                    .text_color(theme::muted()),
                            )
                            .child(if agent {
                                "Your agent".to_owned()
                            } else {
                                format!("Everyone on {key}")
                            }),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.issue.comment = Some(compose(Target::Request(0), ""));
                        this.frame.take_keyboard(INPUT_COMMENT, cx);
                        cx.notify();
                    })),
                INPUT_COMMENT,
                &self.frame,
            )
            .into_any_element();
        }
        // Each audience its hue, as Artoo's pill: your agent's purple, everyone on the issue Jira's blue (the owner,
        // 2026-12-22: a public comment a colour of its own, a plugin's to give).
        let tone = if agent { theme::agent() } else { theme::info() };
        // Who reads it, as Design's audience pill (`.ocomp .aud`): its glyph, who, ▾; ⇥ or a click switches it.
        let to = div()
            .id("tasks-comment-to")
            .h(px(22.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded_full()
            .text_size(px(12.))
            .whitespace_nowrap()
            .cursor_pointer()
            .bg(gpui::Rgba { a: 0.10, ..tone })
            .text_color(tone)
            .hover(move |s| s.bg(gpui::Rgba { a: 0.16, ..tone }))
            .child(
                icons::icon(if agent { "bot" } else { "users" })
                    .size(px(12.))
                    .text_color(tone),
            )
            .child(if agent {
                "Your agent".to_owned()
            } else {
                format!("Everyone on {key}")
            })
            .child(icons::icon("chevron-down").size(px(10.)).text_color(tone))
            .tip(format!(
                "Who reads it  ⇥ {}",
                if agent {
                    format!("Everyone on {key}")
                } else {
                    "your agent".into()
                }
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.issue.to_agent = !this.issue.to_agent;
                cx.notify();
            }));
        let page = cx.entity();
        let acts: artoo_plugin_sdk::kit::composer::ComposeActs = Rc::new(move |act, cx| {
            page.update(cx, |this, cx| match act {
                ComposeAct::Emoji | ComposeAct::PutEmoji(_) => {
                    this.frame.take_keyboard(INPUT_COMMENT, cx);
                    this.compose_tool(COMMENT, &act, cx);
                }
                ComposeAct::Helper(_)
                | ComposeAct::Preview
                | ComposeAct::Format { .. }
                | ComposeAct::CloseEmoji
                | ComposeAct::EmojiPicker(_) => {
                    this.compose_tool(COMMENT, &act, cx);
                }
                ComposeAct::Place {
                    at,
                    shift,
                    clicks,
                    drag,
                    lower,
                } => {
                    if let Some(c) = this.issue.comment.as_mut() {
                        c.place(at, shift, clicks, drag, lower);
                        cx.notify();
                    }
                }
                ComposeAct::Clip => this.pick_comment_files(cx),
                ComposeAct::Dropped(paths) => this.attach_to_comment(paths, cx),
                ComposeAct::Unattach(id) => {
                    if let Some(c) = this.issue.comment.as_mut() {
                        c.unattach(id);
                        cx.notify();
                    }
                }
                ComposeAct::Retry(id) => {
                    if let Some(path) = this.issue.comment.as_mut().and_then(|c| c.retry(id)) {
                        this.upload_comment_file(id, path, cx);
                    }
                }
            });
        });
        let waits = self.issue.comment.as_ref().is_some_and(|c| c.waiting());
        let words = if agent {
            "Send"
        } else if editing {
            "Save"
        } else {
            "Comment"
        };
        // An upload going: Comment waits for it, dimmed, and says why.
        let send = controls::primary_button("tasks-comment-send", words, "⌘↵")
            .when(agent, |d| d.bg(theme::agent()))
            .when(waits, |d| {
                d.opacity(0.5).cursor_default().tip("Waits for the upload")
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.send_comment(false, cx)));
        // Beside Send, as the app's own notes have it: kept with the drafts.
        let keep = div()
            .id("tasks-comment-keep")
            .cursor_pointer()
            .child(
                icons::icon("layers")
                    .size(px(14.))
                    .text_color(theme::muted()),
            )
            .tip("Add to drafts  ⇧⌘↵")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.send_comment(true, cx)));
        let cancel = div()
            .id("tasks-comment-cancel")
            .cursor_pointer()
            .child(icons::icon("x").size(px(14.)).text_color(theme::muted()))
            .tip("Cancel  esc")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_comment(cx)));
        let look = Look {
            tone,
            placeholder: if agent {
                "What should the agent do with this issue?".into()
            } else {
                format!("Comment on {key}").into()
            },
            head: Some(to.into_any_element()),
            lead: None,
            // The Design's comment tools: Mention after List, no Preview's eye (160).
            tools: [
                crate::page::tools(),
                vec![artoo_plugin_sdk::core::markdown::Helper::Mention],
            ]
            .concat(),
            // A new comment has Comment alone, as The Design's (160); an edit or a note for the agent its ✕ too.
            tail: if agent {
                vec![
                    cancel.into_any_element(),
                    keep.into_any_element(),
                    send.into_any_element(),
                ]
            } else if editing {
                vec![cancel.into_any_element(), send.into_any_element()]
            } else {
                vec![send.into_any_element()]
            },
            folded: false,
            focused: true,
            lines: None,
            completion: None,
            measure: div().into_any_element(),
            link_base: None,
            // A comment takes a pasted screenshot, a dropped file or the clip's: the tracker's attachments.
            clip: true,
            preview: false,
        };
        let Some(c) = self.issue.comment.as_ref() else {
            return div().into_any_element();
        };
        let input = c.render_input(look, acts, cx);
        artoo_plugin_sdk::shell::input_box(
            div().id("tasks-comment-box").child(input),
            INPUT_COMMENT,
            &self.frame,
        )
        .into_any_element()
    }

    fn close_comment(&mut self, cx: &mut Context<Self>) {
        self.issue.comment = None;
        self.issue.editing = None;
        self.issue.pending_edit = None;
        self.frame.leave_keyboard(INPUT_COMMENT, cx);
        cx.notify();
    }

    /// The clip or ⇧⌘A in a comment: files picked, attached.
    fn pick_comment_files(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            this.update(cx, |p, cx| p.attach_to_comment(paths, cx)).ok();
        })
        .detach();
    }

    /// `paths` attached to the comment being written: each a tile, uploaded to the issue (a note for the agent keeps
    /// it on this Mac and gives its path).
    fn attach_to_comment(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        for path in paths.into_iter().filter(|p| p.is_file()) {
            let Some(c) = self.issue.comment.as_mut() else {
                return;
            };
            let id = c.attach(path.clone());
            self.upload_comment_file(id, path, cx);
        }
        cx.notify();
    }

    /// Attachment `id` of the comment taken where the comment goes: attached to the issue, its Markdown the tracker's
    /// picture (`*shot.png*`, which goes as `!shot.png|thumbnail!`) or a link; for the agent, its path here.
    fn upload_comment_file(&mut self, id: u64, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let name = (path.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if self.issue.to_agent {
            let shown = path.to_string_lossy().into_owned();
            let md = if is_picture(&name) {
                format!("![{name}](<{shown}>)")
            } else {
                format!("[{name}](<{shown}>)")
            };
            if let Some(c) = self.issue.comment.as_mut() {
                c.uploaded(id, md);
            }
            return cx.notify();
        }
        let (Some(key), Some(site)) = (
            self.issue_key(),
            self.issue_key()
                .and_then(|k| self.store.read(cx).site_for(&k)),
        ) else {
            if let Some(c) = self.issue.comment.as_mut() {
                c.upload_failed(id, "No tracker for this issue".into());
            }
            return cx.notify();
        };
        if let Some(c) = self.issue.comment.as_mut() {
            c.upload_progress(id, 0.3);
        }
        cx.spawn(async move |this, cx| {
            let file = path.clone();
            let sent = cx
                .background_spawn(async move { model::attach(&site, &key, &file) })
                .await;
            this.update(cx, |p, cx| {
                let Some(c) = (p.issue.comment.as_mut())
                    .filter(|c| c.attachments.iter().any(|a| a.id == id && a.path == path))
                else {
                    return;
                };
                match sent {
                    Ok(answer) => c.uploaded(id, attached_markdown(&answer, &name)),
                    Err(why) => c.upload_failed(id, why),
                }
                // The issue's Attachments lists it too.
                p.read_again(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn send_comment(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let Some(c) = self.issue.comment.as_ref() else {
            return;
        };
        if c.waiting() {
            return;
        }
        let text = c.edit.text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        if self.issue.to_agent {
            let site = self
                .store
                .read(cx)
                .issue(&key)
                .map(|i| i.site.clone())
                .unwrap_or_default();
            let data = json!({ "key": key, "site": site }).to_string();
            self.send_to_agent("jira.issue", &data, text, keep, cx);
        } else if let Some(id) = self.issue.pending_edit {
            // Kept as the agent wrote it, the names mentioned as accounts.
            let mine = unnamed(&text, &self.mentionable(&key, cx));
            self.store.update(cx, |s, _| {
                if let Some(p) = s.kept.pending.iter_mut().find(|p| p.id == id) {
                    p.body = mine.clone();
                }
                s.kept.write();
            });
        } else if let Some(id) = self.issue.editing.clone() {
            let body = self.as_wiki(&key, &text, cx);
            let (k, b) = (key.clone(), body.clone());
            self.store.update(cx, |s, cx| {
                s.change(
                    &k.clone(),
                    "comments",
                    Write::comment_edited(&k, &id, &body),
                    move |s| {
                        s.edit_issue(&k, |i| {
                            if let Some(c) = i.comments.iter_mut().find(|c| c.id == id) {
                                c.body = b.clone();
                                c.updated = chrono_like_now();
                            }
                        })
                    },
                    |_, _, _| {},
                    cx,
                )
            });
        } else {
            self.post_comment(&key, &text, cx);
        }
        self.close_comment(cx);
    }

    pub fn comment_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        if self.compose_emoji(COMMENT, event, cx) {
            return Typed::Kept;
        }
        let key = &event.keystroke;
        if key.modifiers.platform && key.key == "enter" {
            if self.issue.comment.as_ref().is_some_and(|c| c.waiting()) {
                return Typed::Kept;
            }
            self.send_comment(key.modifiers.shift, cx);
            return Typed::Leave;
        }
        // ⇧⌘A: a file or an image attached; ⌘V with a screenshot on the clipboard attaches it.
        if key.key == "a"
            && key.modifiers.secondary()
            && key.modifiers.shift
            && key.modifiers.number_of_modifiers() == 2
        {
            self.pick_comment_files(cx);
            return Typed::Kept;
        }
        if let Some(folder) = crate::keep::folder().map(|f| f.join("attachments")) {
            let files = artoo_plugin_sdk::kit::composer::pasted_files(key, &folder, cx);
            if !files.is_empty() {
                self.attach_to_comment(files, cx);
                return Typed::Kept;
            }
        }
        if key.key == "tab"
            && !key.modifiers.platform
            && !key.modifiers.control
            && self.issue.editing.is_none()
            && self.issue.pending_edit.is_none()
        {
            self.issue.to_agent = !self.issue.to_agent;
            cx.notify();
            return Typed::Kept;
        }
        if self.compose_short(COMMENT, key, cx) {
            return Typed::Kept;
        }
        let Some(c) = self.issue.comment.as_mut() else {
            return Typed::Leave;
        };
        let typed = c.edit_key(key, cx);
        cx.notify();
        match typed {
            Written::Cancel => {
                self.close_comment(cx);
                Typed::Leave
            }
            Written::Leave => Typed::Leave,
            Written::Ignored | Written::Changed => Typed::Kept,
        }
    }

    /// Details: the edit screen's other fields, each a control; who reported it.
    fn details(&mut self, issue: &Issue, cx: &mut Context<Self>) -> AnyElement {
        let s = self.store.read(cx);
        let screen: Vec<Field> = match s.screens.get(&issue.row.key) {
            Some(Read::Done(f)) => f.clone(),
            _ => Vec::new(),
        };
        let unseen = s
            .changed
            .get(&issue.row.key)
            .map(|c| c.unseen.clone())
            .unwrap_or_default();
        let reporter = issue.reporter.clone();
        let me_rep = s.is_me(&issue.site, reporter.as_ref());
        let ordered = detail_fields(&screen, !issue.row.labels.is_empty());
        let reporter_place = reporter_at(&ordered);
        let mut reporter_row = reporter.as_ref().map(|rep| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(84.))
                        .flex_none()
                        .text_color(theme::faint())
                        .child("Reporter"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(look::face(&rep.name, me_rep, 16.))
                        .child(rep.name.clone()),
                )
                .into_any_element()
        });
        let key = issue.row.key.clone();
        let mut dl = div().flex().flex_col().gap(px(10.)).text_size(px(13.));
        for (ix, f) in ordered.into_iter().enumerate() {
            if ix == reporter_place {
                dl = dl.children(reporter_row.take());
            }
            let anchor = Anchor::Detail(f.id.clone());
            let open = self.pop_at(&anchor, PopKind::Field(f.id.clone()));
            let value: AnyElement = if f.id == "labels" {
                let labels = issue.row.labels.clone();
                if labels.is_empty() {
                    div()
                        .text_color(theme::faint())
                        .child("Add")
                        .into_any_element()
                } else {
                    // Room over and under the chips, so their round ends stay inside the field's corners, as the
                    // design's (the owner, 2026-11-26).
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.))
                        .py(px(3.))
                        .children(labels.iter().map(|l| look::pill(l)))
                        .into_any_element()
                }
            } else {
                match value_words(&issue.fields[f.id.as_str()]) {
                    Some(w) => div().child(w).into_any_element(),
                    None => div()
                        .text_color(theme::faint())
                        .child("Add")
                        .into_any_element(),
                }
            };
            let (k, a, id) = (key.clone(), anchor.clone(), f.id.clone());
            let changed = unseen.contains(&f.name);
            let many = value_words(&issue.fields[f.id.as_str()]).is_some_and(|w| w.contains(", "));
            let name = detail_name(&f, many);
            dl = dl.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .child(
                        div()
                            .w(px(84.))
                            .flex_none()
                            .pt(px(3.))
                            .text_color(theme::faint())
                            .child(name),
                    )
                    .child(
                        ctl(
                            SharedString::from(format!("detail-{}", f.id)),
                            open,
                            "Change",
                        )
                        .flex_1()
                        .min_w_0()
                        .h_auto()
                        .min_h(px(24.))
                        .text_size(px(12.))
                        .child(value)
                        .children(dot(changed))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.open_pop(PopKind::Field(id.clone()), a.clone(), &k, cx)
                        }))
                        .children(self.pop_here(
                            &anchor,
                            PopKind::Field(f.id.clone()),
                            cx,
                        )),
                    ),
            );
        }
        dl = dl.children(reporter_row.take());
        // When it was made and changed are Activity's first and last rows, not Details' (The Design's 156).
        side_section("Details").child(dl).into_any_element()
    }

    /// Development, under Details (Design round 75, A1): the branches whose names hold the issue's key and the merge
    /// requests that name it, as the tab knows them, each a row that opens it; none when it knows of neither.
    fn development(&mut self, issue: &Issue, cx: &mut Context<Self>) -> Option<AnyElement> {
        let key = issue.row.key.as_str();
        let services = self.frame.services();
        let mut branches: Vec<String> = Vec::new();
        if let Some(b) = services.get::<Rc<dyn Branches>>() {
            for r in b.list(cx).iter() {
                let name = r.name.strip_prefix("origin/").unwrap_or(&r.name).to_owned();
                if names(&name, key) && !branches.contains(&name) {
                    branches.push(name);
                }
            }
        }
        let requests: Vec<Mr> = (services.get::<Rc<dyn Requests>>())
            .map(|r| {
                (r.list(cx).into_iter())
                    .filter(|m| {
                        names(&m.title, key) || names(&m.source, key) || names(&m.description, key)
                    })
                    .collect()
            })
            .unwrap_or_default();
        // A request's branch a row of its own over it, when it was last pushed after it (The Design's 156).
        let mut pushed: Vec<(String, Option<i64>)> = (requests.iter())
            .map(|m| (m.source.clone(), Some(m.updated)))
            .collect();
        for b in branches {
            if !pushed.iter().any(|(p, _)| *p == b) {
                pushed.push((b, None));
            }
        }
        let branches = pushed;
        if branches.is_empty() && requests.is_empty() {
            return None;
        }
        let row = |id: SharedString| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .h(px(28.))
                .px(px(8.))
                .mx(px(-8.))
                .rounded(px(6.))
                .text_size(px(12.))
                .cursor_pointer()
                .hover(|s| s.bg(theme::hover()))
        };
        let mut body = div().flex().flex_col().gap(px(2.));
        for (b, when) in branches {
            let refname = format!("refs/heads/{b}");
            body = body.child(
                row(SharedString::from(format!("dev-branch-{b}")))
                    .child(
                        icons::icon("branch")
                            .size(px(13.))
                            .text_color(theme::muted()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .px(px(6.))
                            .rounded(px(4.))
                            .bg(theme::hover())
                            .font_family(theme::code_font())
                            .text_color(theme::text())
                            .child(b.clone()),
                    )
                    .children(when.map(|t| {
                        div()
                            .flex_none()
                            .text_color(theme::faint())
                            .child(artoo_plugin_sdk::kit::format::short_ago(t))
                    }))
                    .tip_two(b, "Open the branch")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let route = BranchRoute {
                            refname: refname.clone(),
                        }
                        .route();
                        this.frame.open(route, cx);
                    })),
            );
        }
        for m in requests {
            let (state, color) = match m.state {
                MrState::Opened if m.draft => ("Draft", theme::muted()),
                MrState::Opened => ("Open", theme::added()),
                MrState::Merged => ("Merged", theme::accent()),
                MrState::Closed => ("Closed", theme::removed()),
            };
            let number = m.iid;
            // Its title wraps, up to three lines (the owner, 2026-12-22: no cut here); the glyph, number and dot on its
            // first line.
            body = body.child(
                row(SharedString::from(format!("dev-request-{number}")))
                    .h_auto()
                    .min_h(px(28.))
                    .py(px(5.))
                    .items_start()
                    .line_height(px(18.))
                    .child(
                        div().h(px(18.)).flex().items_center().child(
                            icons::icon("merge")
                                .size(px(13.))
                                .text_color(theme::muted()),
                        ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(theme::muted())
                            .child(format!("!{number}")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .line_clamp(3)
                            .text_ellipsis()
                            .text_color(theme::text())
                            .child(m.title.clone()),
                    )
                    .child(
                        div()
                            .h(px(18.))
                            .flex()
                            .items_center()
                            .child(div().flex_none().size(px(6.)).rounded_full().bg(color)),
                    )
                    .tip_two(
                        format!("!{number} {}", m.title),
                        format!("{state} · {}", m.source),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.frame.open(RequestRoute { number }.route(), cx);
                    })),
            );
            // Its description closing the issue: the tracker closes it when the request is merged (The Design's 156).
            if m.state == MrState::Opened && closes(&m.description, key) {
                body = body.child(
                    div()
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .text_color(theme::faint())
                        .child(format!("!{number} closes it on merge")),
                );
            }
        }
        Some(side_section("Development").child(body).into_any_element())
    }

    /// A row of Activity: who did what to the issue and when, the newest first (`n` from it), past the last who made
    /// it.
    fn change_row(&self, issue: &Issue, n: usize, cx: &App) -> AnyElement {
        let s = self.store.read(cx);
        let site = issue.site.as_str();
        let (by, what, at) = match issue.history.iter().rev().nth(n) {
            Some(c) => {
                let to = Person {
                    id: c.to_id.clone(),
                    name: c.to.clone(),
                };
                let to_me = s.is_me(site, Some(&to));
                (c.who.as_ref(), change_words(c, to_me), c.at.as_str())
            }
            None => (
                issue.reporter.as_ref(),
                "made it".into(),
                issue.created.as_str(),
            ),
        };
        let me = s.is_me(site, by);
        let name = by.map_or_else(String::new, |p| p.name.clone());
        let who = match by {
            Some(_) if me => "You".to_owned(),
            Some(p) => p.name.clone(),
            None => "Someone".to_owned(),
        };
        let lead = who.len();
        div()
            .flex()
            .items_start()
            .gap(px(10.))
            .text_size(px(13.))
            .line_height(px(20.))
            .child(div().pt(px(1.)).child(look::face(&name, me, 18.)))
            // Who in the text's colour, what they did after it, as The Design's Activity (156).
            .child(div().flex_1().min_w_0().text_color(theme::muted()).child(
                gpui::StyledText::new(format!("{who} {what}")).with_highlights([(
                    0..lead,
                    gpui::HighlightStyle {
                        color: Some(theme::text().into()),
                        font_weight: Some(FontWeight::MEDIUM),
                        ..Default::default()
                    },
                )]),
            ))
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme::faint())
                    .child(short_when(at)),
            )
            .into_any_element()
    }

    /// An issue's workflow over the page: the board's states in order, the one it is in ringed, the moves from it
    /// numbered as Move to numbers them.
    /// The workflow over the whole window, its middle, the window dimmed (the owner, 2026-11-26: centred, as the
    /// design has it); `viewport` is the window's size.
    pub fn workflow_card(
        &mut self,
        key: &str,
        viewport: gpui::Size<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let s = self.store.read(cx);
        let info = s.board_info().cloned().unwrap_or_default();
        let row = s.row(key).cloned();
        let moves = match s.moves.get(key) {
            Some(Read::Done(m)) => m.clone(),
            _ => Vec::new(),
        };
        let board = s.picked().map(|b| b.name.clone()).unwrap_or_default();
        let read_at = s.moves_at.get(key).copied();
        let url = s.site_for(key).map(|site| site.url.clone());
        let here = row.as_ref().map(|r| info.column_of(&r.state));
        let current = row.as_ref().map(|r| r.state.id.clone()).unwrap_or_default();
        let numbered: Vec<&model::Move> = moves.iter().filter(|m| m.to.id != current).collect();
        // The moves from here as (column, number): the first move into a column numbers it, as Move to does.
        let targets: Vec<(usize, usize)> = info
            .columns
            .iter()
            .enumerate()
            .filter(|(ix, _)| Some(*ix) != here)
            .filter_map(|(ix, c)| {
                numbered
                    .iter()
                    .position(|m| c.states.contains(&m.to.id))
                    .map(|i| (ix, i + 1))
            })
            .collect();
        let edges = wf_edges(info.columns.len(), here, &targets);
        let (width, height) = wf_size(info.columns.len());
        let faint = theme::faint();
        let drawn = edges.clone();
        // Each move from here named on its arrow (The Design's 119): `To review`, `Close · asks Resolution`.
        let named = |n: usize| {
            numbered.get(n - 1).map(|m| match m.asks.first() {
                Some(f) => format!("{} · asks {}", m.name, f.name),
                None => m.name.clone(),
            })
        };
        let mut boxes = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        for e in &drawn {
                            paint_edge(window, bounds.origin, e, faint);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(edges.iter().filter_map(|e| {
                let words = named(e.n?)?;
                // Over a straight arrow or a curve over the boxes, under a curve under them.
                let under = e.badge.1 > WF_TOP + WF_BOX_H;
                let straight = e.a.1 == e.b.1;
                let top = match (straight, under) {
                    (true, _) if e.a.0 < e.b.0 => e.badge.1 - 22.,
                    (true, _) => e.badge.1 + 4.,
                    (false, true) => e.badge.1 + 2.,
                    (false, false) => e.badge.1 - 20.,
                };
                Some(
                    div()
                        .absolute()
                        .left(px(e.badge.0 - 100.))
                        .top(px(top))
                        .w(px(200.))
                        .flex()
                        .justify_center()
                        .text_size(px(11.5))
                        .text_color(if straight {
                            theme::muted()
                        } else {
                            theme::faint()
                        })
                        .whitespace_nowrap()
                        .child(words),
                )
            }));
        let last = info.columns.len().saturating_sub(1);
        for (ix, c) in info.columns.iter().enumerate() {
            // Its category's tint (The Design's `.loz`): to do grey, under way blue, done green.
            let (bg, ink) = match ix {
                0 => (theme::overlay(8), theme::body()),
                ix if ix == last => (theme::added_bg(), theme::added()),
                _ => (theme::info_bg(), theme::info()),
            };
            let at = Some(ix) == here;
            boxes = boxes.child(
                div()
                    .absolute()
                    .left(px(ix as f32 * WF_PITCH))
                    .top(px(WF_TOP))
                    .w(px(WF_BOX_W))
                    .h(px(WF_BOX_H))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .bg(bg)
                    .when(at, |d| d.border_2().border_color(theme::info()))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(c.name.to_uppercase()),
            );
        }
        if let Some(h) = here {
            boxes = boxes.child(
                div()
                    .absolute()
                    .left(px(h as f32 * WF_PITCH - 20.))
                    .top(px(WF_TOP + WF_BOX_H + 8.))
                    .w(px(WF_BOX_W + 40.))
                    .flex()
                    .justify_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::info())
                    .child(self.issue_link(
                        "workflow",
                        key,
                        div().child(format!("{key} is here")),
                        cx,
                    )),
            );
        }
        // The moves from here as the foot's buttons (The Design's 119): the first filled, the others outlined, one that
        // asks for fields with `…`.
        let from = row.as_ref().map(|r| look::display_state(&r.state.name));
        let moves_here: Vec<AnyElement> = numbered
            .iter()
            .enumerate()
            .map(|(ix, m)| {
                let (m, k) = ((*m).clone(), key.to_owned());
                let words = if m.asks.is_empty() {
                    m.name.clone()
                } else {
                    format!("{}…", m.name)
                };
                let id = SharedString::from(format!("wf-move-{ix}"));
                let button = if ix == 0 {
                    artoo_plugin_sdk::kit::components::button_with(
                        id,
                        artoo_plugin_sdk::kit::components::Kind::Primary,
                        artoo_plugin_sdk::kit::components::Size::Bar,
                        Some("arrow-right"),
                        &words,
                    )
                } else {
                    look::button(id, words)
                };
                button
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.workflow = None;
                        if m.asks.is_empty() {
                            this.make_move(
                                &k,
                                &m,
                                artoo_plugin_sdk::serde_json::json!({}),
                                Anchor::Issue,
                                cx,
                            );
                        } else {
                            this.open_move_to(Anchor::Issue, &k, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let shade = div()
            .id("tasks-workflow")
            .w(viewport.width)
            .h(viewport.height)
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::black().opacity(0.45))
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.workflow = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("tasks-workflow-card")
                    .occlude()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .rounded(px(14.))
                    .bg(theme::floating())
                    .border_1()
                    .border_color(theme::float_ring())
                    .shadow_lg()
                    // Its name, where it is read from, ×.
                    .child(
                        div()
                            .h(px(48.))
                            .pl(px(20.))
                            .pr(px(12.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child("Workflow"),
                            )
                            .child(div().text_size(px(12.)).text_color(theme::faint()).child(
                                match read_at {
                                    Some(at) => format!(
                                        "{board} · Jira · read {}",
                                        artoo_plugin_sdk::kit::format::ago(at)
                                    ),
                                    None => format!("{board} · Jira"),
                                },
                            ))
                            .child(div().flex_1())
                            .child(
                                artoo_plugin_sdk::kit::components::icon_button(
                                    "wf-close",
                                    "x",
                                    artoo_plugin_sdk::kit::components::Size::Bar,
                                )
                                .tip("Close  esc")
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.workflow = None;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(div().px(px(30.)).pt(px(8.)).pb(px(14.)).child(boxes))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .pl(px(20.))
                            .pr(px(16.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(theme::border())
                            .children(from.filter(|_| !moves_here.is_empty()).map(|f| {
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme::faint())
                                    .child(format!("From {f}"))
                            }))
                            .children(moves_here)
                            .child(div().flex_1())
                            // Outlined, never words alone (the owner's rule); its glyph first, as The Design's.
                            .children(url.map(|u| {
                                artoo_plugin_sdk::kit::components::button_with(
                                    "wf-jira",
                                    artoo_plugin_sdk::kit::components::Kind::Outlined,
                                    artoo_plugin_sdk::kit::components::Size::Bar,
                                    Some("external"),
                                    &format!("Open in {}", crate::trackers::tracker_of(&u)),
                                )
                                .on_click(move |_, _, cx| cx.open_url(&u))
                            })),
                    ),
            );
        gpui::deferred(
            gpui::anchored()
                .position_mode(gpui::AnchoredPositionMode::Window)
                .position(gpui::point(px(0.), px(0.)))
                .child(shade),
        )
        .with_priority(1)
        .into_any_element()
    }
}

const WF_BOX_W: f32 = 116.;
const WF_BOX_H: f32 = 30.;
const WF_PITCH: f32 = 190.;
const WF_TOP: f32 = 90.;

/// One arrow of the workflow picture: a cubic curve `a` → `b` through `c1`, `c2` (a straight one has its controls on
/// the line), in the picture's own coordinates; `n` is the number Move to gives it, the badge sits at `badge`.
#[derive(Clone, Debug, PartialEq)]
struct WfEdge {
    a: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    b: (f32, f32),
    on: bool,
    n: Option<usize>,
    badge: (f32, f32),
}

/// The picture's size for `count` states in a row.
fn wf_size(count: usize) -> (f32, f32) {
    let w = count.saturating_sub(1) as f32 * WF_PITCH + WF_BOX_W;
    (w, WF_TOP * 2. + WF_BOX_H)
}

/// The arrows of the states' diagram: the way forward between neighbours always (faint), and the moves `targets`
/// (column, number) from the column `here` in the accent: a neighbour by a straight arrow (forward above the middle of
/// the boxes' sides, back below it), a state further on by a curve over the boxes, one further back by a curve under.
fn wf_edges(count: usize, here: Option<usize>, targets: &[(usize, usize)]) -> Vec<WfEdge> {
    let (fwd, back) = (WF_TOP + WF_BOX_H * 0.35, WF_TOP + WF_BOX_H * 0.75);
    let x = |ix: usize| ix as f32 * WF_PITCH;
    let straight = |a: (f32, f32), b: (f32, f32), on, n| WfEdge {
        a,
        c1: (a.0 + (b.0 - a.0) / 3., a.1),
        c2: (a.0 + (b.0 - a.0) * 2. / 3., a.1),
        b,
        on,
        n,
        badge: ((a.0 + b.0) / 2., a.1),
    };
    let mut out = Vec::new();
    let moved =
        |from: usize, to: usize| here == Some(from) && targets.iter().any(|(t, _)| *t == to);
    for ix in 0..count.saturating_sub(1) {
        if !moved(ix, ix + 1) {
            out.push(straight(
                (x(ix) + WF_BOX_W, fwd),
                (x(ix + 1), fwd),
                false,
                None,
            ));
        }
    }
    let Some(h) = here else { return out };
    for &(t, n) in targets {
        let span = t.abs_diff(h);
        let lift = (24. + 16. * (span as f32 - 1.)).min(90.);
        if span == 1 && t > h {
            out.push(straight((x(h) + WF_BOX_W, fwd), (x(t), fwd), true, Some(n)));
        } else if span == 1 {
            out.push(straight(
                (x(h), back),
                (x(t) + WF_BOX_W, back),
                true,
                Some(n),
            ));
        } else if t > h {
            let (a, b) = ((x(h) + 80., WF_TOP), (x(t) + 40., WF_TOP - 2.));
            out.push(WfEdge {
                a,
                c1: (a.0, WF_TOP - lift),
                c2: (b.0, WF_TOP - lift),
                b,
                on: true,
                n: Some(n),
                badge: ((a.0 + b.0) / 2., WF_TOP - lift * 0.75),
            });
        } else {
            let bottom = WF_TOP + WF_BOX_H;
            let (a, b) = ((x(h) + 40., bottom), (x(t) + 80., bottom + 2.));
            out.push(WfEdge {
                a,
                c1: (a.0, bottom + lift),
                c2: (b.0, bottom + lift),
                b,
                on: true,
                n: Some(n),
                badge: ((a.0 + b.0) / 2., bottom + lift * 0.75),
            });
        }
    }
    out
}

/// Paints `e` from `origin`: its curve and the arrowhead at its end; a curve past a neighbour dashed (The Design's
/// 119: `.skip`, `.back`).
fn paint_edge(window: &mut Window, origin: gpui::Point<Pixels>, e: &WfEdge, color: Rgba) {
    let at = |p: (f32, f32)| gpui::point(origin.x + px(p.0), origin.y + px(p.1));
    if e.a.1 == e.b.1 {
        let mut line = gpui::PathBuilder::stroke(px(1.4));
        line.move_to(at(e.a));
        line.cubic_bezier_to(at(e.b), at(e.c1), at(e.c2));
        if let Ok(path) = line.build() {
            window.paint_path(path, color);
        }
    } else {
        // The curve walked in small steps, every other 4 px drawn.
        let point = |t: f32| {
            let u = 1. - t;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
            };
            (
                f(e.a.0, e.c1.0, e.c2.0, e.b.0),
                f(e.a.1, e.c1.1, e.c2.1, e.b.1),
            )
        };
        let (mut walked, mut last) = (0., e.a);
        for step in 1..=240 {
            let p = point(step as f32 / 240.);
            let len = ((p.0 - last.0).powi(2) + (p.1 - last.1).powi(2)).sqrt();
            if ((walked / 4.) as u32).is_multiple_of(2) {
                let mut dash = gpui::PathBuilder::stroke(px(1.4));
                dash.move_to(at(last));
                dash.line_to(at(p));
                if let Ok(path) = dash.build() {
                    window.paint_path(path, color);
                }
            }
            walked += len;
            last = p;
        }
    }
    let (dx, dy) = (e.b.0 - e.c2.0, e.b.1 - e.c2.1);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (dx, dy) = (dx / len, dy / len);
    let tail = (e.b.0 - dx * 8., e.b.1 - dy * 8.);
    let mut head = gpui::PathBuilder::fill();
    head.add_polygon(
        &[
            at(e.b),
            at((tail.0 - dy * 4., tail.1 + dx * 4.)),
            at((tail.0 + dy * 4., tail.1 - dx * 4.)),
        ],
        true,
    );
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

/// A part of a text as the page draws it.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    /// Markdown between pictures.
    Words(String),
    /// A picture of the attachments, where its name stands.
    Picture(Attachment),
}

/// A time of the tracker's as The Design's side column says it: `3h`, `2d`, `Nov 3`.
fn short_when(text: &str) -> String {
    match model::stamp(text) {
        Some(at) => artoo_plugin_sdk::kit::format::short_ago(at),
        None => model::day_month(text),
    }
}

/// Whether a request's description closes issue `key` on merge: `Closes PAY-412`, `fixes`, `resolves`, as GitLab's and
/// GitHub's closing words.
fn closes(description: &str, key: &str) -> bool {
    let words: Vec<String> = (description.split(|c: char| c.is_whitespace() || c == ','))
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let key = key.to_lowercase();
    words.windows(2).any(|w| {
        matches!(
            w[0].as_str(),
            "close"
                | "closes"
                | "closed"
                | "fix"
                | "fixes"
                | "fixed"
                | "resolve"
                | "resolves"
                | "resolved"
        ) && w[1] == key
    })
}

/// The Details rows the design names, in its order: Labels, Component, Due, Story points, Fix version (its 156).
const DESIGNED: [&str; 5] = [
    "labels",
    "components",
    "duedate",
    "customfield_10016",
    "fixVersions",
];

/// Where Reporter stands among Details' rows: after the design's, before the rest of the edit screen.
fn reporter_at(rows: &[Field]) -> usize {
    (rows.iter())
        .take_while(|f| DESIGNED.contains(&f.id.as_str()))
        .count()
}

/// Details' rows of an edit screen, in the design's order and then the screen's: a field the page shows elsewhere
/// is left out, a text of many lines among them. Labels are shown while the screen is not read, if the issue has some.
fn detail_fields(screen: &[Field], labels: bool) -> Vec<Field> {
    // The facts row's and the page's own are not repeated here.
    const SHOWN: [&str; 14] = [
        "summary",
        "description",
        "issuetype",
        "priority",
        "assignee",
        "reporter",
        "project",
        "parent",
        "customfield_10020",
        "sprint",
        "comment",
        "attachment",
        "issuelinks",
        "epic",
    ];
    let mut ordered: Vec<Field> = Vec::new();
    for want in DESIGNED {
        if let Some(f) = screen.iter().find(|f| f.id == want) {
            ordered.push(f.clone());
        }
    }
    for f in screen {
        if !SHOWN.contains(&f.id.as_str())
            && !f.long()
            && !ordered.iter().any(|o| o.id == f.id)
            && !f.id.starts_with("customfield_1001")
        {
            ordered.push(f.clone());
        }
    }
    if screen.is_empty() && labels {
        ordered.push(Field {
            id: "labels".into(),
            name: "Labels".into(),
            kind: "array".into(),
            items: "string".into(),
            ..Default::default()
        });
    }
    ordered
}

/// An edit screen's texts of many lines that hold words, in the screen's order, each with its wiki text.
fn long_texts(screen: &[Field], fields: &Value) -> Vec<(Field, String)> {
    (screen.iter())
        .filter(|f| f.long() && f.id != "description")
        .filter_map(|f| {
            let text = fields[f.id.as_str()].as_str()?.trim();
            (!text.is_empty()).then(|| (f.clone(), text.to_owned()))
        })
        .collect()
}

/// Markdown `md` cut at each picture of `attachments` named in it (`*name.png*`, as wiki's `!name.png|thumbnail!`
/// reads): the words before it, the picture, the words after; a fenced code block is left whole, words that are only
/// blank are left out.
fn pieces(md: &str, attachments: &[Attachment]) -> Vec<Piece> {
    let names: Vec<(String, &Attachment)> = (attachments.iter())
        .filter(|a| a.image() && !a.name.is_empty())
        .map(|a| (format!("*{}*", a.name), a))
        .collect();
    let mut out = Vec::new();
    let mut words = String::new();
    let mut fenced = false;
    let said = |words: &mut String, out: &mut Vec<Piece>| {
        let at_start = out.is_empty();
        let text = if at_start {
            words.trim_end()
        } else {
            words.trim()
        };
        if !text.trim().is_empty() {
            out.push(Piece::Words(text.to_owned()));
        }
        words.clear();
    };
    for line in md.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced || names.is_empty() {
            words.push_str(line);
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find('*') {
            let found = (names.iter()).find(|(n, _)| {
                rest[at..].starts_with(n.as_str())
                    && !(rest[..at].ends_with('*') || at == 0 && words.ends_with('*'))
                    && !rest[at + n.len()..].starts_with('*')
            });
            match found {
                Some((n, a)) => {
                    words.push_str(&rest[..at]);
                    said(&mut words, &mut out);
                    out.push(Piece::Picture((*a).clone()));
                    rest = &rest[at + n.len()..];
                }
                None => {
                    words.push_str(&rest[..=at]);
                    rest = &rest[at + 1..];
                }
            }
        }
        words.push_str(rest);
    }
    said(&mut words, &mut out);
    out
}

/// The pictures of `pieces`.
fn pictures(pieces: Vec<Piece>) -> impl Iterator<Item = Attachment> {
    pieces.into_iter().filter_map(|p| match p {
        Piece::Picture(a) => Some(a),
        Piece::Words(_) => None,
    })
}

/// An issue's pictures in the order its page shows them: those standing in its description, then in its comments,
/// then the rest of its attachments' as Attachments tiles them; each once.
fn page_pictures(issue: &Issue) -> Vec<Attachment> {
    let at = &issue.attachments;
    let standing = (model::paragraphs(&issue.description).iter())
        .flat_map(|p| pictures(pieces(p, at)))
        .collect::<Vec<_>>();
    let commented = (issue.comments.iter())
        .flat_map(|c| pictures(pieces(&wiki::to_markdown(c.body.trim()), at)))
        .collect::<Vec<_>>();
    let tiled = issue.attachments.iter().filter(|a| a.image()).cloned();
    let mut out: Vec<Attachment> = Vec::new();
    for a in standing.into_iter().chain(commented).chain(tiled) {
        if !out.iter().any(|x| x.id == a.id) {
            out.push(a);
        }
    }
    out
}

/// Two texts line by line: what is only theirs struck red, what is only yours green.
/// A Details row's name in the design's words, not the tracker's field name: `Due`, `Component`, `Story points`.
fn detail_name(f: &Field, many: bool) -> String {
    let one_or_more = |one: &str, more: &str| if many { more } else { one }.to_owned();
    match f.id.as_str() {
        "duedate" => "Due".into(),
        "components" => one_or_more("Component", "Components"),
        "fixVersions" => one_or_more("Fix version", "Fix versions"),
        "customfield_10016" => "Story points".into(),
        _ => f.name.clone(),
    }
}

fn diff_lines(theirs: &str, mine: &str) -> Div {
    let a: Vec<&str> = theirs.lines().collect();
    let b: Vec<&str> = mine.lines().collect();
    let mut out = div()
        .flex()
        .flex_col()
        .font_family(theme::code_font())
        .text_size(px(12.));
    for l in &a {
        if !b.contains(l) {
            out = out.child(
                div()
                    .px(px(6.))
                    .bg(theme::removed_line())
                    .child(format!("- {l}")),
            );
        }
    }
    for l in &b {
        if !a.contains(l) {
            out = out.child(
                div()
                    .px(px(6.))
                    .bg(theme::added_line())
                    .child(format!("+ {l}")),
            );
        }
    }
    out
}

/// Now as the tracker writes a time, for a change shown before the tracker answers.
fn chrono_like_now() -> String {
    let secs = crate::store::now();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Back from days to a civil date (Howard Hinnant's `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000+0000",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Whether a file named `name` is a picture the tracker shows where it stands.
fn is_picture(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg"]
        .iter()
        .any(|e| lower.ends_with(e))
}

/// The Markdown for a file the tracker attached (`answer`, Jira's list of attachments or Trello's one): a picture by
/// its name alone (`*shot.png*`, which `wiki::from_markdown` sends as `!shot.png|thumbnail!`), any other file a link to it.
fn attached_markdown(answer: &Value, sent: &str) -> String {
    let one = if answer.is_array() {
        &answer[0]
    } else {
        answer
    };
    let name = (one["filename"].as_str())
        .or(one["name"].as_str())
        .unwrap_or(sent)
        .to_owned();
    let url = (one["content"].as_str())
        .or(one["url"].as_str())
        .unwrap_or_default();
    if is_picture(&name) && !name.contains(' ') {
        format!("*{name}*")
    } else if url.is_empty() {
        name
    } else {
        format!("[{name}]({url})")
    }
}

/// Whether `text` names issue `key`: `PAY-412` in `fix/PAY-412-rounding` or `Closes pay-412`, not in `PAY-4121`.
fn names(text: &str, key: &str) -> bool {
    let (text, key) = (text.to_lowercase(), key.to_lowercase());
    let mut from = 0;
    while let Some(at) = text[from..].find(&key) {
        let start = from + at;
        let end = start + key.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        if !before.is_some_and(|c| c.is_alphanumeric())
            && !after.is_some_and(|c| c.is_ascii_digit())
        {
            return true;
        }
        from = end;
    }
    false
}

/// What a change did, as Activity says it after who did it: `moved it to In progress`, `assigned it to you`.
fn change_words(c: &model::Change, to_me: bool) -> String {
    let to = c.to.as_str();
    match c.field.as_str() {
        "status" => format!("moved it to {}", look::display_state(to)),
        "assignee" if to.is_empty() => "unassigned it".into(),
        "assignee" if to_me => "assigned it to you".into(),
        "assignee" => format!(
            "assigned it to {}",
            to.split_whitespace().next().unwrap_or(to)
        ),
        "priority" => format!("set its priority to {to}"),
        "summary" => "renamed it".into(),
        "description" => "edited its description".into(),
        "Sprint" if to.is_empty() => "took it out of its sprint".into(),
        "Sprint" => format!("put it in {to}"),
        "labels" => "changed its labels".into(),
        "resolution" if to.is_empty() => "reopened it".into(),
        "resolution" => format!("resolved it as {to}"),
        "Epic Link" | "Parent" | "IssueParentAssociation" if !to.is_empty() => {
            format!("put it under {to}")
        }
        "Attachment" if to.is_empty() => "removed an attachment".into(),
        "Attachment" => format!("attached {to}"),
        "Link" => "changed its links".into(),
        "duedate" if to.is_empty() => "cleared its due date".into(),
        "duedate" => format!("set its due date to {}", model::day_month(to)),
        field => format!("changed {}", field.to_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_key_is_named_whole_in_a_branch_or_a_title() {
        assert!(names("fix/PAY-412-rounding", "PAY-412"));
        assert!(names("Closes pay-412.", "PAY-412"));
        assert!(!names("fix/PAY-4121", "PAY-412"));
        assert!(!names("XPAY-412", "PAY-412"));
        assert!(!names("refund rounding", "PAY-412"));
    }

    #[test]
    fn a_change_is_said_as_activity_says_it() {
        let c = |field: &str, to: &str| model::Change {
            field: field.into(),
            to: to.into(),
            ..Default::default()
        };
        assert_eq!(
            change_words(&c("status", "In Progress"), false),
            "moved it to In progress"
        );
        assert_eq!(
            change_words(&c("assignee", "Avery Quinn"), true),
            "assigned it to you"
        );
        assert_eq!(
            change_words(&c("assignee", "Avery Quinn"), false),
            "assigned it to Avery"
        );
        assert_eq!(change_words(&c("assignee", ""), false), "unassigned it");
        assert_eq!(
            change_words(&c("Sprint", "Sprint 34"), false),
            "put it in Sprint 34"
        );
    }

    #[test]
    fn details_rows_use_the_designs_words() {
        let f = |id: &str, name: &str| Field {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        assert_eq!(super::detail_name(&f("duedate", "Due date"), false), "Due");
        assert_eq!(
            super::detail_name(&f("components", "Components"), false),
            "Component"
        );
        assert_eq!(
            super::detail_name(&f("components", "Components"), true),
            "Components"
        );
        assert_eq!(
            super::detail_name(&f("fixVersions", "Fix versions"), false),
            "Fix version"
        );
        assert_eq!(super::detail_name(&f("x", "Severity"), false), "Severity");
    }

    #[test]
    fn workflow_arrows_go_straight_to_a_neighbour_and_curve_over_or_under_the_rest() {
        // Four states, the issue in the second: 1 → review, 2 → done (over), 3 → to do (a neighbour back).
        let e = super::wf_edges(4, Some(1), &[(0, 3), (2, 1), (3, 2)]);
        let on: Vec<_> = e.iter().filter(|e| e.on).collect();
        assert_eq!(on.len(), 3);
        // The neighbour arrows are straight; the skip is a curve rising above the boxes.
        let skip = on.iter().find(|e| e.n == Some(2)).unwrap();
        assert!(skip.c1.1 < super::WF_TOP && skip.badge.1 < super::WF_TOP);
        let next = on.iter().find(|e| e.n == Some(1)).unwrap();
        assert_eq!(next.a.1, next.b.1);
        let back = on.iter().find(|e| e.n == Some(3)).unwrap();
        assert!(back.a.0 > back.b.0 && back.a.1 > next.a.1);
        // The faint way forward stays where no move is: 0 → 1 and 2 → 3, not 1 → 2.
        let faint: Vec<_> = e.iter().filter(|e| !e.on).map(|e| e.a.0).collect();
        assert_eq!(
            faint,
            vec![super::WF_BOX_W, 2. * super::WF_PITCH + super::WF_BOX_W]
        );
        // A move back past a state curves under the boxes.
        let e = super::wf_edges(4, Some(3), &[(0, 1)]);
        let under = e.iter().find(|e| e.on).unwrap();
        assert!(under.c1.1 > super::WF_TOP + super::WF_BOX_H);
        // No state to be in: only the faint way.
        assert!(super::wf_edges(3, None, &[]).iter().all(|e| !e.on));
    }
    use super::*;

    #[test]
    fn now_reads_back_as_the_same_time() {
        let text = chrono_like_now();
        let back = model::stamp(&text).unwrap();
        assert!((back - crate::store::now()).abs() < 5, "{text}");
    }

    #[test]
    fn a_fields_value_reads_as_words() {
        assert_eq!(value_words(&json!({"name": "2.5"})), Some("2.5".into()));
        assert_eq!(
            value_words(&json!([{"name": "Refunds API"}, {"name": "Ledger"}])),
            Some("Refunds API, Ledger".into())
        );
        assert_eq!(value_words(&json!(3.0)), Some("3.0".into()));
        assert_eq!(value_words(&json!("2026-11-13")), Some("Fri 13 Nov".into()));
        assert_eq!(value_words(&Value::Null), None);
    }

    #[test]
    fn the_pages_pictures_are_the_descriptions_first_then_the_rest_once_each() {
        let file = |id: &str, name: &str, mime: &str| Attachment {
            id: id.into(),
            name: name.into(),
            mime: mime.into(),
            ..Default::default()
        };
        let issue = Issue {
            description: "Before.\n\n!ledger.png|thumbnail!\n\nAfter.\n\n!ledger.png!".into(),
            attachments: vec![
                file("1", "replay.png", "image/png"),
                file("2", "ledger.png", "image/png"),
                file("3", "refund-log.txt", "text/plain"),
            ],
            ..Default::default()
        };
        let ids: Vec<String> = page_pictures(&issue).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["2", "1"]);
        let issue = Issue {
            comments: vec![Comment {
                body: "Seen here: !replay.png|thumbnail!".into(),
                ..Default::default()
            }],
            ..issue
        };
        let ids: Vec<String> = page_pictures(&issue).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["2", "1"]);
        let issue = Issue {
            attachments: (issue.attachments.iter().cloned())
                .chain([file("4", "after.png", "image/png")])
                .collect(),
            comments: vec![Comment {
                body: "!after.png!".into(),
                ..Default::default()
            }],
            ..issue
        };
        let ids: Vec<String> = page_pictures(&issue).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["2", "4", "1"]);
    }

    #[test]
    fn a_picture_named_among_words_is_drawn_where_it_stands() {
        let shot = Attachment {
            id: "1".into(),
            name: "shot.png".into(),
            mime: "image/png".into(),
            ..Default::default()
        };
        let at = std::slice::from_ref(&shot);
        let words = |s: &str| Piece::Words(s.into());
        assert_eq!(
            pieces("Seen here: *shot.png* after the split.", at),
            [
                words("Seen here:"),
                Piece::Picture(shot.clone()),
                words("after the split.")
            ]
        );
        assert_eq!(pieces("*shot.png*", at), [Piece::Picture(shot.clone())]);
        // A name that is no picture of the issue, bold, or in a code block stays words.
        for md in [
            "*other.png* stays",
            "**shot.png** stays",
            "```\n*shot.png*\n```",
        ] {
            assert_eq!(pieces(md, at), [words(md)]);
        }
    }
}

#[cfg(test)]
mod attached_tests {
    use super::*;

    #[test]
    fn a_file_attached_to_a_comment_reads_as_the_tracker_shows_it() {
        let jira = json!([{ "filename": "shot.png", "content": "https://x/secure/attachment/1/shot.png" }]);
        assert_eq!(attached_markdown(&jira, "shot.png"), "*shot.png*");
        assert_eq!(
            crate::wiki::from_markdown("*shot.png*"),
            "!shot.png|thumbnail!"
        );
        let log = json!([{ "filename": "run.log", "content": "https://x/a/run.log" }]);
        assert_eq!(
            attached_markdown(&log, "run.log"),
            "[run.log](https://x/a/run.log)"
        );
        let trello = json!({ "name": "card shot.png", "url": "https://t/a.png" });
        assert_eq!(
            attached_markdown(&trello, "x"),
            "[card shot.png](https://t/a.png)"
        );
    }

    #[test]
    fn a_text_of_many_lines_is_a_section_of_its_own_not_a_details_row() {
        let f = |id: &str, name: &str, custom: &str| Field {
            id: id.into(),
            name: name.into(),
            kind: "string".into(),
            custom: custom.into(),
            ..Default::default()
        };
        let screen = [
            f("description", "Description", ""),
            f(
                "customfield_10050",
                "Acceptance criteria",
                "com.atlassian.jira.plugin.system.customfieldtypes:textarea",
            ),
            f(
                "customfield_10051",
                "Team",
                "com.atlassian.jira.plugin.system.customfieldtypes:textfield",
            ),
            f("environment", "Environment", ""),
        ];
        let rows: Vec<String> = (super::detail_fields(&screen, false).into_iter())
            .map(|f| f.id)
            .collect();
        assert_eq!(rows, ["customfield_10051"]);
        let fields = json!({
            "description": "The whole story",
            "customfield_10050": "h3. Given\n* a refund:\n** of {{0.01}}\n",
            "environment": "  ",
        });
        let long: Vec<(String, String)> = (super::long_texts(&screen, &fields).into_iter())
            .map(|(f, t)| (f.name, t))
            .collect();
        assert_eq!(
            long,
            [(
                "Acceptance criteria".to_owned(),
                "h3. Given\n* a refund:\n** of {{0.01}}".to_owned()
            )]
        );
    }

    #[test]
    fn reporter_follows_the_designs_rows_before_the_rest_of_the_screen() {
        let f = |id: &str| Field {
            id: id.into(),
            name: id.into(),
            ..Default::default()
        };
        let screen = [
            f("customfield_10060"),
            f("fixVersions"),
            f("environment_team"),
            f("labels"),
            f("duedate"),
        ];
        let rows = super::detail_fields(&screen, false);
        let ids: Vec<&str> = rows.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "labels",
                "duedate",
                "fixVersions",
                "customfield_10060",
                "environment_team"
            ]
        );
        assert_eq!(super::reporter_at(&rows), 3);
        assert_eq!(
            super::reporter_at(&super::detail_fields(&[f("customfield_10060")], false)),
            0
        );
        assert_eq!(super::reporter_at(&[]), 0);
    }

    #[test]
    fn a_pages_rows_that_come_and_go_are_spliced_where_they_are() {
        use super::{Part, spliced};
        let old = [Part::Head, Part::Tabs, Part::Comment(0), Part::Composer];
        assert_eq!(spliced(&old, &old), (4..4, 0));
        let more = [
            Part::Head,
            Part::Tabs,
            Part::Comment(0),
            Part::Comment(1),
            Part::Composer,
        ];
        assert_eq!(spliced(&old, &more), (3..3, 1));
        let activity = [Part::Head, Part::Tabs, Part::Change(0)];
        assert_eq!(spliced(&old, &activity), (2..4, 1));
        assert_eq!(spliced(&old, &old[1..]), (0..1, 0));
    }
}
