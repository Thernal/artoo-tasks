//! The Tasks space in one tab: its own page, the boards; a board's page, as a list beside a preview or as columns; the
//! drafts' page; an issue's page, the popovers both open, a note for an agent (#212) on a paragraph or on the board as it
//! is filtered, in the app's composer. Drawn in `board.rs`, `issue.rs`, `pop.rs`, `sheet.rs`; the boards and the
//! page bar in `side.rs` and `bar.rs`.

use crate::agents::{self as places_of, BOARD, DRAFTS, ISSUE};
use crate::board::row_line;
use crate::keep::{Group, View};
use crate::lines::Lines;
use crate::look;
use crate::model::BoardId;
use crate::store::{Ask, Read, Store};
use artoo_plugin_sdk::agents::places;
use artoo_plugin_sdk::agents::tab::Agents;
use artoo_plugin_sdk::core::markdown::Helper;
use artoo_plugin_sdk::core::route::Route;
use artoo_plugin_sdk::core::textedit::TextEdit;
use artoo_plugin_sdk::gpui::{
    self, AnyElement, App, ClipboardItem, Context, Entity, KeyDownEvent, Keystroke, ListAlignment,
    ListState, Pixels, Point, Window, div, prelude::*,
};
use artoo_plugin_sdk::kit::composer::{
    Audience, Compose, ComposeAct, FootEvent, FootLook, Look, OnFoot, Room, Short, Target,
    Typed as Written,
};
use artoo_plugin_sdk::kit::emoji_picker::PickerKey;
use artoo_plugin_sdk::kit::fresh::SlotAction;
use artoo_plugin_sdk::kit::{controls, markdown, motion, px, room, theme};
use artoo_plugin_sdk::shell::{Frame, MenuItem, Typed, spaces};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

/// The space's id.
pub const SPACE: &str = "tasks";
/// The note composer's input.
pub const NOTE: &str = "tasks.note";
/// A popover's input: its filter, its keys.
pub const INPUT_POP: &str = "tasks.pop";
/// The comment composer's.
pub const INPUT_COMMENT: &str = "tasks.comment";
/// The description being edited.
pub const INPUT_DESC: &str = "tasks.description";
/// The sub-tasks' empty row.
pub const INPUT_SUB: &str = "tasks.subtask";
/// The summary being edited.
pub const INPUT_TITLE: &str = "tasks.title";

/// Where a popover hangs: a row of the board, the preview, the issue page's facts, a sub-task, a detail, the
/// people of the bar's faces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anchor {
    Row(String),
    Preview,
    Issue,
    Sub(String),
    Detail(String),
    Faces,
    /// A select of New task, by its field.
    Sheet(String),
    /// The bar's Start with an agent.
    Bar,
    /// The bar's sprint picker.
    Picker,
    /// The bar's board picker.
    Boards,
    /// The selection bar's Move to.
    Selection,
}

impl Anchor {
    pub fn id(&self) -> String {
        match self {
            Anchor::Row(k) => format!("row-{k}"),
            Anchor::Preview => "pv".into(),
            Anchor::Bar => "bar".into(),
            Anchor::Issue => "issue".into(),
            Anchor::Sub(k) => format!("sub-{k}"),
            Anchor::Detail(f) => format!("detail-{f}"),
            Anchor::Faces => "faces".into(),
            Anchor::Sheet(f) => format!("sheet-{f}"),
            Anchor::Picker => "picker".into(),
            Anchor::Boards => "boards".into(),
            Anchor::Selection => "selection".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PopKind {
    /// Move to: the moves the workflow allows.
    Move,
    /// A move that asks for fields.
    Ask,
    Assign,
    Epic,
    /// Everyone on the board, of the bar's faces.
    People,
    /// A field's values, by its id: priority, sprint, labels, components.
    Field(String),
    /// A select of New task, by its field.
    Sheet(String),
    /// The board's slices: its sprints, the Backlog, Past sprints.
    Sprints,
    /// The project's boards, the way back to none.
    Boards,
    /// Which chat starts on the issue, and its move.
    Start,
    /// Move to a sprint or the Backlog: of the issue it is about, else of the issues selected.
    MoveTo,
}

/// A popover open.
pub struct Pop {
    pub kind: PopKind,
    pub anchor: Anchor,
    /// The issue it is about.
    pub key: String,
    pub filter: String,
    pub edit: TextEdit,
    /// The row the keyboard is on.
    pub at: usize,
    /// A move that asks, and the value picked for each field it asks.
    pub ask: Option<crate::model::Move>,
    pub asked: Vec<usize>,
    /// The sprint picker's letters type into its filter, once `/` asked for it.
    pub find: bool,
    /// The sprint picker's Past sprints unfolded.
    pub past: bool,
    /// The keyboard's row put on the one ticked, once the rows are there (The Design's 130: the state it is in).
    pub placed: bool,
}

/// Where a note for the agent is being written.
pub enum Spot {
    /// Paragraph `para` of issue `key`'s description, on site `site`.
    Para {
        key: String,
        site: String,
        para: usize,
    },
    /// The board picked as it is filtered now, with how many issues it shows.
    Board {
        board: BoardId,
        name: String,
        mine: bool,
        count: Option<usize>,
    },
}

/// A note for the agent being written.
pub struct Note {
    pub spot: Spot,
    pub compose: Compose,
}

/// The tools a composer of the page shows, as the app's own boxes: bold, code, link, list; Preview after them.
pub fn tools() -> Vec<Helper> {
    vec![Helper::Bold, Helper::Code, Helper::Link, Helper::Bullet]
}

/// Where a composer of the page is: the note's, a comment's, the description's, the sheet's.
pub type ComposeOf = for<'a> fn(&'a mut Page) -> Option<&'a mut Compose>;

/// A composer of the kit's, empty, for `target`.
pub fn compose(target: Target, text: &str) -> Compose {
    Compose {
        path: String::new(),
        old: false,
        first: None,
        line: 0,
        code: String::new(),
        edit: TextEdit::new(text.to_owned()),
        at: String::new(),
        target,
        error: None,
        preview: false,
        pick: 0,
        closed: None,
        page: None,
        file: None,
        #[cfg(not(artoo_sdk_7))]
        answers: None,
        attachments: Vec::new(),
        emoji: None,
    }
}

pub struct Page {
    pub store: Entity<Store>,
    pub frame: Rc<dyn Frame>,
    pub route: Option<Route>,
    pub note: Option<Note>,
    /// The issue picked on the board.
    pub pick: Option<String>,
    /// The groups folded; Done's column is folded until it is in `unfolded`.
    pub folded_ids: HashSet<String>,
    pub unfolded: HashSet<String>,
    /// The input that has the keyboard, as the page last drew it: what the tab draws of the page (the side panel,
    /// the bar's faces and their popover) runs inside the tab's update, so it may not ask the tab (`Frame::typing`).
    pub typing: Option<&'static str>,
    /// Start with an agent moves the issue too.
    pub start_moves: bool,
    /// The connect card shows every way in, not the easiest alone.
    pub connect_ways: bool,
    /// What last folded or opened, and how tall each fold was drawn: every fold moves, in size and alpha (#110).
    pub motion: motion::Marks,
    pub folds: motion::Folds,
    pub heights: room::Heights,
    pub pop: Option<Pop>,
    /// A move the tracker refused: where its reason shows, and to what it was.
    pub refusal: Option<(Anchor, String)>,
    /// The first issue the last move refused, for its toast's Show it.
    pub refused_move: Option<String>,
    pub refused_to: Option<String>,
    /// The workflow of an issue shown over the page.
    pub workflow: Option<String>,
    /// The drafts' page on screen (`tasks.drafts`), the one picked.
    pub drafts: bool,
    /// Tasks' own page grouped by state, not by board (Group ▾ there, Design round 78, A1b).
    pub work_by_state: bool,
    /// Tasks' own page as columns of cards, To do, In progress, Done (List · Board there, Design round 78, A1b).
    pub work_columns: bool,
    pub draft_pick: Option<u64>,
    /// The list's lines, the swimlanes' and each column's cards (by the column's name), each drawn as far as seen.
    pub list_lines: Lines,
    pub lane_lines: Lines,
    pub column_lines: HashMap<String, Lines>,
    pub issue_list: ListState,
    /// The issue page's composers and fields.
    pub issue: crate::issue::IssueState,
    /// The New task sheet, when open.
    pub sheet: Option<crate::sheet::Sheet>,
    /// A task made from a column, waiting for its page to move it there.
    pub arriving: Option<crate::sheet::Arriving>,
    /// Whether New task is over the window: the part's `Overlay` reads it.
    pub sheet_shown: Rc<std::cell::Cell<bool>>,
    /// The tab's accounts, whose form the connect card draws.
    pub accounts: Option<Entity<crate::accounts::Accounts>>,
    /// The project this tab's space is of, as the page last drew it: what the shell's hooks read, since a hook may
    /// not read the tab (`project_now`).
    pub here: String,
    /// The connect card on screen in place of the board, `+` beside Boards pressed with this many accounts read:
    /// one more and the board is back.
    pub connecting: Option<usize>,
    /// The last reassignment, which its toast's Undo gives back.
    pub undo_assign: Option<crate::pop::Undo>,
    /// The issues last moved to a sprint or the Backlog, on their board: what the toast's Undo takes back.
    pub undo_sprint: Option<(BoardId, crate::slices::Moved)>,
    /// The issues checked on the board, in the order checked: what the selection bar moves.
    pub selected: Vec<String>,
    /// Whether the tab's window is in front: what is on screen is read again each minute only while it is.
    pub front: bool,
    /// The board's freshness slot, hairline and skeleton, as they move between frames (round 41).
    pub fresh: crate::fresh::Freshness,
    /// Whether this tab's agents tell the page of their notes (`watch_notes`).
    notes_watched: bool,
    /// The issue pages this tab said hold a note not sent: the menu's rows that wear the note's dot.
    noted: Rc<RefCell<HashSet<Route>>>,
}

/// The menu told of the issues whose notes began or stopped waiting since it was last told.
fn say_noted(agents: &dyn Agents, said: &RefCell<HashSet<Route>>, cx: &mut App) {
    let now = places_of::noted(agents.comments(cx));
    let before = said.replace(now.clone());
    for route in now.difference(&before) {
        spaces::set_note(cx, route.clone(), true);
    }
    for route in before.difference(&now) {
        spaces::set_note(cx, route.clone(), false);
    }
}

/// Whether the app's foot of a note for the agent has Send, with Add to drafts beside it; before, it kept every one.
const SENDS: bool = cfg!(artoo_sdk_7);

impl Page {
    pub fn new(store: Entity<Store>, frame: Rc<dyn Frame>, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |p: &mut Self, _, cx| {
            p.sheet_heard(cx);
            cx.notify()
        })
        .detach();
        // What is on screen is read again every minute while the window is in front (the store's loop), and as it
        // comes there (`Page::window_front`): someone else's change shows (`Store::note_change`).
        let page = cx.weak_entity();
        store.update(cx, |s, _| s.watch_page(page));
        // Once the tab is made, so its agents are there before the space is first drawn.
        let page = cx.weak_entity();
        cx.defer(move |cx| {
            page.update(cx, |p, cx| p.watch_notes(cx)).ok();
        });
        Self {
            store,
            frame,
            route: None,
            note: None,
            pick: None,
            folded_ids: HashSet::new(),
            unfolded: HashSet::new(),
            typing: None,
            start_moves: true,
            connect_ways: false,
            motion: motion::Marks::default(),
            folds: motion::Folds::default(),
            heights: room::Heights::default(),
            pop: None,
            refusal: None,
            refused_move: None,
            refused_to: None,
            workflow: None,
            drafts: false,
            work_by_state: false,
            work_columns: false,
            draft_pick: None,
            list_lines: Lines::default(),
            lane_lines: Lines::default(),
            column_lines: HashMap::new(),
            // What is under the edge is laid out before it comes in, about a page of it.
            issue_list: ListState::new(0, ListAlignment::Top, px(600.)),
            issue: Default::default(),
            sheet: None,
            arriving: None,
            sheet_shown: Rc::default(),
            accounts: None,
            here: String::new(),
            connecting: None,
            undo_assign: None,
            undo_sprint: None,
            selected: Vec::new(),
            front: true,
            fresh: Default::default(),
            notes_watched: false,
            noted: Rc::default(),
        }
    }

    /// Tells the menu which issues hold a note not sent, now and as this tab's agents change theirs; nothing until
    /// the tab has its agents.
    fn watch_notes(&mut self, cx: &mut Context<Self>) {
        if self.notes_watched {
            return;
        }
        let Some(agents) = self.frame.services().get::<Rc<dyn Agents>>() else {
            return;
        };
        self.notes_watched = true;
        say_noted(&*agents, &self.noted, cx);
        // Held weakly: the agents keep what they tell.
        let (weak, noted) = (Rc::downgrade(&agents), self.noted.clone());
        agents.on_comments(
            Rc::new(move |cx| {
                if let Some(agents) = weak.upgrade() {
                    say_noted(&*agents, &noted, cx);
                }
            }),
            cx,
        );
    }

    /// The project this tab's space is of, as last drawn.
    pub fn project(&self) -> &str {
        &self.here
    }

    /// The tab's project, read from the tab: its main working tree, whatever worktree is open; empty with none. Read
    /// in the page's own drawing alone: the shell's hooks run while the tab is being changed.
    fn project_now(&self, cx: &App) -> String {
        let places = self.frame.places(cx);
        (places.project.or(places.root))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The connect card on screen, over the board: another tracker for the project.
    pub fn connect(&mut self, cx: &mut Context<Self>) {
        self.connecting = Some(self.store.read(cx).sites_in(&self.here).len());
        self.connect_ways = false;
        cx.notify();
    }

    /// The connect card gone: the project's boards on screen.
    pub fn connected(&mut self, cx: &mut Context<Self>) {
        self.connecting = None;
        self.connect_ways = false;
        if let Some(accounts) = self.accounts.clone() {
            accounts.update(cx, |a, cx| a.close_in_space(cx));
        }
        cx.notify();
    }

    /// The issue page's key, when one is on screen.
    pub fn issue_key(&self) -> Option<String> {
        self.route
            .as_ref()
            .filter(|r| r.kind == ISSUE)
            .and_then(places_of::key_of)
    }

    /// Whether a board's page is on screen.
    pub fn on_board(&self) -> bool {
        self.route.as_ref().is_some_and(|r| r.kind == BOARD)
    }

    /// Board `id`'s page opened, as a request's is: it stays open under the space.
    pub fn open_board(&mut self, id: &crate::model::BoardId, cx: &mut Context<Self>) {
        self.frame.open(places_of::board_route(id), cx);
    }

    /// The drafts' page opened.
    pub fn open_drafts(&mut self, cx: &mut Context<Self>) {
        self.frame.open(places_of::drafts_route(), cx);
    }

    /// The tab's window come to the front (`front`) or gone behind another: what is on screen is read again as it
    /// comes.
    pub fn window_front(&mut self, front: bool, cx: &mut Context<Self>) {
        let came = front && !self.front;
        self.front = front;
        if came {
            self.refresh(cx);
        }
    }

    /// The issue or the board on screen read again by hand: all of it.
    pub fn read_again(&mut self, cx: &mut Context<Self>) {
        self.read_shown(Ask::Reload, cx);
    }

    /// The issue or the board on screen read again, quietly.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.read_shown(Ask::Refresh, cx);
    }

    /// The board in a state of round 41's page for a snapshot (`Store::force_fresh`), its read begun long enough ago
    /// that the hairline and the tints show.
    pub fn force_fresh(&mut self, state: &str, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| s.force_fresh(state, cx));
        let long = std::time::Instant::now() - Duration::from_secs(2);
        let (reading, nothing) = match state {
            "loading" | "slice" => (true, true),
            "refreshing" => (true, false),
            _ => (false, false),
        };
        self.fresh.force(reading, nothing, long);
        cx.notify();
    }

    /// The board's freshness slot clicked: what waits shown (`1 moved ↑`), or the board read again (`↻`).
    pub fn slot_clicked(&mut self, action: SlotAction, cx: &mut Context<Self>) {
        match action {
            SlotAction::ShowHeld => self.store.update(cx, |s, cx| s.let_in(cx)),
            SlotAction::Retry | SlotAction::Reconnect => self.read_again(cx),
        }
    }

    fn read_shown(&mut self, ask: Ask, cx: &mut Context<Self>) {
        let key = self.issue_key();
        let site = self.route.as_ref().and_then(places_of::site_of);
        let (work, project) = (self.on_work(), self.project().to_owned());
        self.store.update(cx, |s, cx| match key {
            Some(key) => s.read_issue(&key, site.as_deref(), true, cx),
            None if work => s.read_work(&project, cx),
            None => s.read_board(ask, cx),
        });
    }

    /// What is on screen now; read anew when it was just opened.
    pub fn show(&mut self, route: Option<&Route>, fresh: bool, cx: &mut Context<Self>) {
        if self.route.as_ref() != route {
            self.pop = None;
            self.refusal = None;
            self.workflow = None;
        }
        self.route = route.cloned();
        self.drafts = route.is_some_and(|r| r.kind == DRAFTS);
        let board = route.and_then(places_of::board_of);
        if board.is_some() {
            places_of::set_last_board(route.cloned());
        }
        let key = self.issue_key();
        if self
            .arriving
            .as_ref()
            .is_some_and(|a| Some(&a.key) != key.as_ref())
        {
            self.arriving = None;
        }
        // A paragraph asked for as the page opens; coming back to the page leaves it as it was.
        let para = route.filter(|_| fresh).and_then(places_of::para_of);
        self.issue.at_para = para;
        self.issue.to_para = if para.is_some() { 6 } else { 0 };
        self.issue.para_spot.set(None);
        let site = route.and_then(places_of::site_of);
        let project = self.here.clone();
        if !project.is_empty() {
            self.store.update(cx, |s, cx| s.show_project(&project, cx));
        }
        self.store.update(cx, |s, cx| match key {
            Some(key) => {
                s.read_issue(&key, site.as_deref(), fresh, cx);
                s.read_screen(&key, cx);
            }
            None => {
                s.read_boards(cx);
                match board {
                    Some(id) if s.board.as_ref() != Some(&id) => s.pick_board(id, cx),
                    Some(_) => s.read_board(if fresh { Ask::Refresh } else { Ask::Show }, cx),
                    None => {}
                }
            }
        });
        cx.notify();
    }

    /// Issue `key` picked on the board: read whole for the preview.
    pub fn pick_row(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.pick.as_deref() != Some(key) {
            self.pick = Some(key.to_owned());
            self.refusal = None;
        }
        let k = key.to_owned();
        self.store
            .update(cx, |s, cx| s.read_issue(&k, None, false, cx));
        cx.notify();
    }

    /// Issue `key`'s page opened.
    pub fn open_issue(&mut self, key: &str, cx: &mut Context<Self>) {
        let host = self
            .store
            .read(cx)
            .site_for(key)
            .map(|s| s.key().to_owned());
        self.frame
            .open(places_of::issue_route(key, host.as_deref()), cx);
    }

    /// ↑ ↓ on the board: the next row picked.
    pub fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let shown = match self.on_work() {
            true => self.work_shown(cx),
            false => self.board_shown(cx),
        };
        let Some(shown) = shown else {
            return;
        };
        let order = shown.order(&|id| self.folded(id));
        let at = self
            .pick
            .as_ref()
            .and_then(|k| order.iter().position(|x| x == k));
        let next = match (at, down) {
            (Some(i), true) => (i + 1).min(order.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => 0,
        };
        if let Some(key) = order.get(next).cloned() {
            self.pick_row(&key, cx);
            self.list_lines.reveal(&row_line(&key));
        }
    }

    /// ↵ on the board: the picked issue opened.
    pub fn open_picked(&mut self, cx: &mut Context<Self>) {
        if self.drafts {
            if let Some(id) = self.draft_pick {
                self.open_draft(id, cx);
            }
            return;
        }
        if let Some(key) = self.pick.clone() {
            self.open_issue(&key, cx);
        }
    }

    /// The issue a key acts on: the page's, else the one picked on the board.
    pub fn acted_on(&self) -> Option<String> {
        (self.issue_key()).or_else(|| self.pick.clone().filter(|_| self.on_board()))
    }

    /// Where a key's popover hangs: the issue page's facts, else the picked row.
    fn key_anchor(&self, sub: bool) -> Option<(Anchor, String)> {
        if let Some(key) = self.issue_key() {
            return Some((
                if sub {
                    Anchor::Detail(String::new())
                } else {
                    Anchor::Issue
                },
                key,
            ));
        }
        let key = self.pick.clone()?;
        Some((Anchor::Row(key.clone()), key))
    }

    /// ⌥S: Move to on the issue on screen or picked.
    pub fn key_move(&mut self, cx: &mut Context<Self>) {
        if let Some((anchor, key)) = self.key_anchor(false) {
            self.open_pop(PopKind::Move, anchor, &key, cx);
        }
    }

    /// A: its people list.
    pub fn key_assign(&mut self, cx: &mut Context<Self>) {
        if let Some((anchor, key)) = self.key_anchor(false) {
            self.open_pop(PopKind::Assign, anchor, &key, cx);
        }
    }

    /// I: the issue given to you.
    pub fn key_assign_me(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.acted_on() else {
            return;
        };
        let s = self.store.read(cx);
        let host = s
            .site_for(&key)
            .map(|x| x.key().to_owned())
            .unwrap_or_default();
        let me = s.me.get(&host).cloned();
        if me.is_some() {
            self.assign(&key, me, cx);
        }
    }

    /// ⇧E: its epic.
    pub fn key_epic(&mut self, cx: &mut Context<Self>) {
        if let Some((anchor, key)) = self.key_anchor(false) {
            let anchor = if anchor == Anchor::Issue {
                Anchor::Detail("epic".into())
            } else {
                anchor
            };
            self.open_pop(PopKind::Epic, anchor, &key, cx);
        }
    }

    /// V: List or Board.
    pub fn toggle_view(&mut self, cx: &mut Context<Self>) {
        if self.on_work() {
            self.work_columns = !self.work_columns;
            return cx.notify();
        }
        self.store.update(cx, |s, cx| {
            if let Some(b) = s.board.clone() {
                let v = s.kept.view(&b);
                s.kept.set_view(
                    b,
                    View {
                        board: !v.board,
                        ..v
                    },
                );
            }
            cx.notify();
        });
    }

    pub fn set_columns(&mut self, columns: bool, cx: &mut Context<Self>) {
        if self.on_work() {
            self.work_columns = columns;
            return cx.notify();
        }
        self.set_board_columns(columns, cx);
    }

    /// The board shown in columns, or as a list, whatever page is on screen: a board opened a moment ago is not
    /// on screen yet (the snapshot's `tasks:columns`).
    pub fn set_board_columns(&mut self, columns: bool, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            if let Some(b) = s.board.clone() {
                let v = s.kept.view(&b);
                s.kept.set_view(
                    b,
                    View {
                        board: columns,
                        ..v
                    },
                );
            }
            cx.notify();
        });
    }

    /// The board grouped by `group`.
    pub fn set_group(&mut self, group: Group, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            if let Some(b) = s.board.clone() {
                let v = s.kept.view(&b);
                s.kept.set_view(b, View { group, ..v });
            }
            cx.notify();
        });
    }

    /// Display ▾ (The Design's board bar, `sliders`): the list with its sub-tasks or without, its empty groups or
    /// without, kept for the board.
    pub fn display_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let page = cx.entity().downgrade();
        let items = move |cx: &App| {
            let now = page
                .upgrade()
                .map(|p| {
                    let s = p.read(cx).store.read(cx);
                    s.board.as_ref().map(|b| s.kept.view(b)).unwrap_or_default()
                })
                .unwrap_or_default();
            let toggle = |words: &'static str, on: bool, flip: fn(View) -> View| {
                let page = page.clone();
                MenuItem::new(words, move |_, cx| {
                    page.update(cx, |p, cx| {
                        p.store.update(cx, |s, cx| {
                            if let Some(b) = s.board.clone() {
                                let v = s.kept.view(&b);
                                s.kept.set_view(b, flip(v));
                            }
                            cx.notify();
                        })
                    })
                    .ok();
                })
                .checked(on)
            };
            vec![vec![
                toggle("Sub-tasks", !now.hide_subtasks, |v| View {
                    hide_subtasks: !v.hide_subtasks,
                    ..v
                }),
                toggle("Empty groups", !now.hide_empty, |v| View {
                    hide_empty: !v.hide_empty,
                    ..v
                }),
            ]]
        };
        live_menu(&self.frame, at, items, cx);
    }

    /// G, or Group ▾: State, Story, Epic.
    pub fn group_menu(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let at = at.unwrap_or_else(|| gpui::point(px(600.), px(120.)));
        // Tasks' own page: by board or by state.
        if self.on_work() {
            let page = cx.entity().downgrade();
            let items = move |cx: &App| {
                let now = page.upgrade().is_some_and(|p| p.read(cx).work_by_state);
                let items = [("Board", false), ("State", true)]
                    .into_iter()
                    .map(|(word, by_state)| {
                        let page = page.clone();
                        MenuItem::new(word, move |_, cx| {
                            page.update(cx, |p, cx| {
                                p.work_by_state = by_state;
                                cx.notify();
                            })
                            .ok();
                        })
                        .checked(now == by_state)
                    })
                    .collect();
                vec![items]
            };
            return live_menu(&self.frame, at, items, cx);
        }
        let page = cx.entity().downgrade();
        let items = move |cx: &App| {
            let now = page
                .upgrade()
                .and_then(|p| {
                    let s = p.read(cx).store.read(cx);
                    s.board.as_ref().map(|b| s.kept.view(b).group)
                })
                .unwrap_or_default();
            let items = [Group::State, Group::Story, Group::Epic]
                .into_iter()
                .map(|g| {
                    let page = page.clone();
                    MenuItem::new(g.word(), move |_, cx| {
                        page.update(cx, |p, cx| p.set_group(g, cx)).ok();
                    })
                    .checked(g == now)
                })
                .collect();
            vec![items]
        };
        live_menu(&self.frame, at, items, cx);
    }

    /// A face of the bar's faces picked, or let go.
    pub fn toggle_face(&mut self, id: &str, cx: &mut Context<Self>) {
        let id = id.to_owned();
        self.store.update(cx, |s, cx| {
            if s.faces.contains(&id) {
                s.faces.retain(|f| *f != id);
            } else {
                s.faces.push(id);
            }
            cx.notify();
        });
    }

    pub fn note_open(&self) -> bool {
        self.note.is_some()
    }

    pub fn board_note_open(&self) -> bool {
        self.note
            .as_ref()
            .is_some_and(|n| matches!(n.spot, Spot::Board { .. }))
    }

    /// A note for the agent on the board picked, as it is filtered now (its ⋯, ⌘K).
    pub fn open_board_note(&mut self, cx: &mut Context<Self>) {
        let count = self.board_shown(cx).map(|s| s.count);
        let s = self.store.read(cx);
        let Some(board) = s.picked().cloned() else {
            self.frame
                .error("Open a board to write a note on it".into(), cx);
            return;
        };
        let spot = Spot::Board {
            board: board.key(),
            name: board.name.clone(),
            mine: s.only_mine(),
            count,
        };
        self.open_note(spot, cx);
    }

    /// What the page bar's `⋯` holds: an issue's branch name and link to copy (its key is selectable on its page)
    /// and a note for an agent on it; a board's note and link.
    pub fn more_items(page: &Entity<Self>, cx: &App) -> Vec<MenuItem> {
        let p = page.read(cx);
        let s = p.store.read(cx);
        let weak = page.downgrade();
        let copy = |words: String, text: Option<String>| match text {
            Some(t) => MenuItem::new(words, move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(t.clone()))
            }),
            None => MenuItem::off(words),
        };
        match p.issue_key() {
            Some(key) => {
                let url = s.issue(&key).map(|i| i.url.clone());
                let branch = s.issue(&key).map(|i| branch_name(&key, &i.row.summary));
                vec![
                    copy("Copy branch name".into(), branch),
                    copy("Copy link".into(), url),
                    MenuItem::new("Note for an agent…", move |_, cx| {
                        weak.update(cx, |p, cx| p.note_on_first_paragraph(cx)).ok();
                    })
                    .key("C"),
                ]
            }
            // Tasks' own page: no board to write on, the accounts the project reads.
            None if p.on_work() => {
                let project = p.project().to_owned();
                let mut items = Vec::new();
                let w = weak.clone();
                items.push(MenuItem::new("Drafts", move |_, cx| {
                    w.update(cx, |p, cx| p.open_drafts(cx)).ok();
                }));
                items.push(MenuItem::new("Connect a tracker…", move |_, cx| {
                    weak.update(cx, |p, cx| p.connect(cx)).ok();
                }));
                for site in s.sites_in(&project) {
                    let (store, project) = (p.store.clone(), project.clone());
                    let host = site.key().to_owned();
                    let words = format!("Stop reading {host} in this project");
                    items.push(MenuItem::new(words, move |_, cx| {
                        store
                            .update(cx, |s, cx| s.link(&project, &host, false, cx))
                            .ok();
                    }));
                }
                items
            }
            None => {
                let link = (s.picked())
                    .and_then(|b| Some(crate::model::board_url(&s.site_of(&b.site)?, &b.id)));
                vec![
                    MenuItem::new("Note for an agent…", move |_, cx| {
                        weak.update(cx, |p, cx| p.open_board_note(cx)).ok();
                    })
                    .key("C"),
                    copy("Copy link".into(), link),
                ]
            }
        }
    }

    /// C on an issue's page: a note on its first paragraph.
    pub fn note_on_first_paragraph(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.issue_key() else {
            return;
        };
        let site = self
            .store
            .read(cx)
            .issue(&key)
            .map(|i| i.site.clone())
            .unwrap_or_default();
        let para = self.issue.hovered_para.unwrap_or(1);
        self.open_note(Spot::Para { key, site, para }, cx);
    }

    pub fn open_note(&mut self, spot: Spot, cx: &mut Context<Self>) {
        self.note = Some(Note {
            spot,
            compose: compose(Target::Agent, ""),
        });
        self.frame.take_keyboard(NOTE, cx);
        cx.notify();
    }

    /// A composer's toolbar pressed: a helper on its text, Preview, the emoji picker, or the folded tools' menu;
    /// false for any other act.
    pub fn compose_tool(
        &mut self,
        of: ComposeOf,
        act: &ComposeAct,
        cx: &mut Context<Self>,
    ) -> bool {
        match act {
            ComposeAct::Helper(helper) => {
                if let Some(c) = of(self) {
                    c.apply(*helper);
                }
            }
            ComposeAct::Preview => {
                if let Some(c) = of(self) {
                    c.toggle_preview();
                }
            }
            ComposeAct::Emoji => {
                if let Some(c) = of(self) {
                    c.open_emoji();
                }
            }
            ComposeAct::PutEmoji(name) => {
                if let Some(c) = of(self) {
                    c.put_emoji(name);
                }
            }
            ComposeAct::CloseEmoji => {
                if let Some(c) = of(self) {
                    c.emoji = None;
                }
            }
            ComposeAct::EmojiPicker(edit) => {
                if let Some(picker) = of(self).and_then(|c| c.emoji.as_mut()) {
                    edit(picker);
                }
            }
            ComposeAct::Format { at, tools } => {
                let preview = of(self).is_some_and(|c| c.preview);
                let page = cx.entity().downgrade();
                let press = move |act: ComposeAct| {
                    let page = page.clone();
                    move |_: &mut Window, cx: &mut App| {
                        page.update(cx, |p, cx| p.compose_tool(of, &act, cx)).ok();
                    }
                };
                let mut helpers: Vec<MenuItem> = (tools.iter())
                    .map(|&h| {
                        // The tip's name and keys: `Link — text, then …  ⌘⇧K` as `Link` and `⌘⇧K`.
                        let (_, tip) = markdown::helper_look(h);
                        let (name, key) = tip.split_once("  ").unwrap_or((tip, ""));
                        let name = name.split(" — ").next().unwrap_or(name);
                        MenuItem::new(name, press(ComposeAct::Helper(h))).key(key)
                    })
                    .collect();
                // ☺ after List, as along the box.
                let list = tools.iter().position(|&h| h == Helper::Bullet);
                let emoji = MenuItem::new("Emoji", press(ComposeAct::Emoji));
                let key = if cfg!(target_os = "macos") {
                    "⌃⌘E"
                } else {
                    ""
                };
                helpers.insert(list.map_or(helpers.len(), |at| at + 1), emoji.key(key));
                let preview = MenuItem::new("Preview", press(ComposeAct::Preview))
                    .key("⌘⇧P")
                    .checked(preview);
                self.frame.menu(*at, vec![helpers, vec![preview]], cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// A key of a composer's emoji picker, done: ⌃⌘E opens or closes it, and while it is open every key is its
    /// own, ↵ putting the emoji picked into the text. False for a key the composer is to take.
    pub fn compose_emoji(
        &mut self,
        of: ComposeOf,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(c) = of(self) else {
            return false;
        };
        let toggle = Compose::emoji_key(&event.keystroke);
        match c.emoji.as_mut() {
            None if toggle => c.open_emoji(),
            None => return false,
            Some(_) if toggle => c.emoji = None,
            Some(picker) => match picker.key(event, false, cx) {
                Some(PickerKey::Pick(Some(name))) => c.put_emoji(&name),
                Some(PickerKey::Pick(None) | PickerKey::Close) => c.emoji = None,
                None => {}
            },
        }
        cx.notify();
        true
    }

    /// ⌘B ⌘I ⇧⌘X ⇧⌘E ⇧⌘K or ⇧⌘P on a composer, done: whether the key was one of them.
    pub fn compose_short(
        &mut self,
        of: ComposeOf,
        key: &Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        match Compose::shortcut(key) {
            Some(Short::Helper(helper)) => self.compose_tool(of, &ComposeAct::Helper(helper), cx),
            Some(Short::Preview) => self.compose_tool(of, &ComposeAct::Preview, cx),
            None => false,
        }
    }

    /// A key while the note has the keyboard.
    pub fn note_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        if self.compose_emoji(|p| p.note.as_mut().map(|n| &mut n.compose), event, cx) {
            return Typed::Kept;
        }
        let key = &event.keystroke;
        if key.modifiers.platform && key.key == "enter" {
            // ⇧⌘↵ keeps it with the drafts; an app whose foot has no Send yet keeps every one.
            self.add_note(key.modifiers.shift || !SENDS, cx);
            return Typed::Leave;
        }
        if self.compose_short(|p| p.note.as_mut().map(|n| &mut n.compose), key, cx) {
            return Typed::Kept;
        }
        let Some(note) = self.note.as_mut() else {
            return Typed::Leave;
        };
        let typed = note.compose.edit_key(key, cx);
        cx.notify();
        match typed {
            Written::Cancel => {
                self.note = None;
                Typed::Leave
            }
            Written::Leave => Typed::Leave,
            Written::Ignored | Written::Changed => Typed::Kept,
        }
    }

    /// The note sent to the agent, at its place; with `keep`, to the tab's drafts.
    fn add_note(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(note) = self.note.take() else {
            return;
        };
        let body = note.compose.edit.text().trim().to_owned();
        if body.is_empty() {
            return;
        }
        let (kind, data) = match &note.spot {
            Spot::Para { key, site, para } => {
                ("jira.issue", places_of::paragraph_place(key, site, *para))
            }
            Spot::Board {
                board,
                name,
                mine,
                count,
            } => (
                "jira.board",
                places_of::board_place(board, name, *mine, *count),
            ),
        };
        self.send_to_agent(kind, &data, body, keep, cx);
        self.frame.leave_keyboard(NOTE, cx);
        cx.notify();
    }

    /// `body` sent to the agent, on the place of `kind` `data`, or with `keep` added to the tab's drafts; the Agents
    /// window shown. No chat to take it: it waits there, and the card asks which.
    pub fn send_to_agent(
        &mut self,
        kind: &str,
        data: &str,
        body: String,
        keep: bool,
        cx: &mut Context<Self>,
    ) {
        let agents = self.frame.services().get::<Rc<dyn Agents>>();
        match (places::on(cx, kind, data), agents) {
            (Some(on), Some(agents)) => {
                let id = agents.add_comment(places::note(on, body), cx);
                let here = std::path::PathBuf::from(&self.here);
                if !keep {
                    let nowhere = agents.send(vec![id], &here, cx);
                    if !nowhere.is_empty() {
                        agents.pick_chat(nowhere, &here, &here, cx);
                    }
                }
                self.frame
                    .show_tool(Some(artoo_plugin_sdk::agents::view::WINDOW), cx);
            }
            _ => self.frame.error("Notes for agents are not here".into(), cx),
        }
    }

    /// The app's composer, for the agent, at its place.
    pub fn composer(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(note) = &self.note else {
            return div().into_any_element();
        };
        // Who reads it as the design's chip says it: the chat's mark, its agent and its folder (the owner, 2026-11-26).
        let agents = self.frame.services().get::<Rc<dyn Agents>>();
        let chat = (agents.as_ref()).and_then(|a| {
            a.route_of(None, std::path::Path::new(&self.here), cx)
                .map(|c| (a, c))
        });
        let (mark, words) = match chat {
            Some((a, c)) => {
                let agent = c
                    .agent
                    .split_whitespace()
                    .next()
                    .unwrap_or("Agent")
                    .to_owned();
                let folder = (c.repo.file_name())
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let words = if folder.is_empty() {
                    agent
                } else {
                    format!("{agent} · {folder}")
                };
                (Some(a.mark(&c.session, cx)), words)
            }
            None => (None, "Your agent".to_owned()),
        };
        // Drawn as a request's note for the agent is, by the same pieces: its `To:` chip, its place under it, its foot
        // (the owner, 2026-11-26: a comment here is a request's comment).
        let audience = || Audience {
            words: words.clone(),
            mark,
            both: false,
            switch: false,
            #[cfg(artoo_sdk_7)]
            hue: None,
        };
        let foot_page = cx.entity().downgrade();
        let on: OnFoot = Rc::new(move |event, cx| {
            foot_page
                .update(cx, |this, cx| match event {
                    FootEvent::Cancel => {
                        this.note = None;
                        this.frame.leave_keyboard(NOTE, cx);
                        cx.notify();
                    }
                    FootEvent::Add => this.add_note(!SENDS, cx),
                    #[cfg(artoo_sdk_7)]
                    FootEvent::AddToReview => this.add_note(true, cx),
                    #[cfg(not(artoo_sdk_7))]
                    FootEvent::More(at) => {
                        let text = (this.note.as_ref())
                            .map(|n| n.compose.edit.text().to_owned())
                            .unwrap_or_default();
                        let copy = MenuItem::new("Copy as markdown", move |_, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()))
                        });
                        this.frame.menu(at, vec![vec![copy]], cx);
                    }
                    _ => {}
                })
                .ok();
        });
        let head = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.))
            // Who reads it, and no box saying where: the page shows where it is written (the owner, 2026-11-27).
            .child(note.compose.audience_chip(&audience(), on.clone()))
            .into_any_element();
        let tail = note.compose.foot(
            FootLook {
                audience: audience(),
                room: Room::L,
                review: false,
            },
            on,
        );
        let page = cx.entity();
        let acts: artoo_plugin_sdk::kit::composer::ComposeActs = Rc::new(move |act, cx| {
            page.update(cx, |this, cx| {
                // The picker takes the keyboard its box has: a press on ☺ reaches nothing else.
                if matches!(act, ComposeAct::Emoji | ComposeAct::PutEmoji(_)) {
                    this.frame.take_keyboard(NOTE, cx);
                }
                if this.compose_tool(|p| p.note.as_mut().map(|n| &mut n.compose), &act, cx) {
                    return;
                }
                if let (
                    Some(note),
                    ComposeAct::Place {
                        at,
                        shift,
                        clicks,
                        drag,
                        lower,
                    },
                ) = (this.note.as_mut(), act)
                {
                    note.compose.place(at, shift, clicks, drag, lower);
                    cx.notify();
                }
            });
        });
        let look = Look {
            tone: theme::agent(),
            placeholder: "What should the agent do here?".into(),
            head: Some(head),
            lead: None,
            tools: tools(),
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
        let input = note.compose.render_input(look, acts, cx);
        artoo_plugin_sdk::shell::input_box(
            div().id("tasks-note-box").child(input),
            NOTE,
            &self.frame,
        )
        .into_any_element()
    }

    /// The board's own page: the board, the drafts, or what is missing for them; the connect card while the project
    /// reads no tracker, or while `+` asked for another.
    fn own_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let project = self.here.clone();
        let s = self.store.read(cx);
        let sites = s.sites_in(&project);
        match self.connecting {
            Some(n) if sites.len() > n => self.connecting = None,
            Some(_) => return self.connect_page(&project, !sites.is_empty(), cx),
            None if sites.is_empty() => return self.connect_page(&project, false, cx),
            None => {}
        }
        if self.drafts {
            return self.drafts_page(cx);
        }
        let s = self.store.read(cx);
        let boards = s.boards_in(&project);
        // The board picked is another project's, in a window behind: this one's is picked once it is in front.
        let elsewhere = (s.board.as_ref()).is_some_and(|b| !sites.iter().any(|x| x.key() == b.0));
        if let Some(Read::Failed(why)) = boards {
            let list = (self.list_frame())
                .child(look::not_read(
                    "tasks-boards-again",
                    "Can’t read the boards".into(),
                    why,
                    cx.listener(|this, _, _, cx| {
                        this.store.update(cx, |s, cx| s.read_boards_again(cx))
                    }),
                ))
                .into_any_element();
            return self.beside_none(list, cx);
        }
        if elsewhere && !self.on_work() {
            let list = (self.list_frame())
                .child(crate::board::skeleton_in_page("tasks-board-elsewhere", 6))
                .into_any_element();
            return self.beside_none(list, cx);
        }
        // No board the token can read: where to fix it (Design round 78, B4); New task is off in the bar.
        if matches!(&boards, Some(Read::Done(b)) if b.is_empty()) {
            // The site as the person knows it, not the key that tells a second account on it apart.
            let host = sites
                .first()
                .map(|x| x.host().to_owned())
                .unwrap_or_default();
            let settings = controls::row_button("tasks-accounts", "")
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    artoo_plugin_sdk::kit::icons::icon("settings")
                        .size(px(12.))
                        .text_color(theme::muted()),
                )
                .child("Open Settings → Accounts")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.frame
                        .open_settings(artoo_plugin_sdk::hosts::connect::SETTINGS, cx)
                }))
                .into_any_element();
            let list = (self.list_frame())
                .child(controls::empty_state(
                    "triangle-alert",
                    "No board this token can read".into(),
                    format!(
                        "The token for {host} reaches no project. Give it read access, or use another \
                         token."
                    ),
                    Some(settings),
                ))
                .into_any_element();
            return self.beside_none(list, cx);
        }
        if self.on_work() {
            return self.work_page(cx);
        }
        self.board(cx)
    }

    /// Fold `key` set moving: drawn on its way, then still — the shell's side panel too, which this page's own
    /// redraw does not reach.
    pub(crate) fn moved(&mut self, key: &str, cx: &mut Context<Self>) {
        self.motion.mark(key);
        let frame = self.frame.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(motion::BASE + Duration::from_millis(120))
                .await;
            this.update(cx, |_, cx| {
                cx.notify();
                frame.redraw(cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
        let frame = self.frame.clone();
        cx.defer(move |cx| frame.redraw(cx));
    }

    /// `drawn`, issue `key` as it is written at `place`: ⌘-click (Ctrl elsewhere) opens it in the browser; a plain
    /// click is whatever the key stands on takes it for.
    pub(crate) fn issue_link(
        &self,
        place: &str,
        key: &str,
        drawn: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = gpui::SharedString::from(format!("key-{place}-{key}"));
        let key = key.to_owned();
        drawn
            .id(id)
            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                if e.modifiers().secondary()
                    && let Some(url) = this.store.read(cx).browse_url(&key)
                {
                    cx.stop_propagation();
                    cx.open_url(&url);
                }
            }))
    }

    /// `content` folding open or shut under `key`, moving while `key`'s mark is fresh.
    pub(crate) fn folding(
        &self,
        key: &str,
        open: bool,
        content: impl IntoElement + 'static,
    ) -> Option<AnyElement> {
        motion::folding(
            &self.folds,
            &self.heights,
            self.motion.recent(key),
            key,
            open,
            content,
        )
    }

    pub(crate) fn page_frame_own(&self) -> gpui::Div {
        artoo_plugin_sdk::kit::island()
            .flex_1()
            .flex()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(theme::editor())
    }
}

/// A branch's name for issue `key`: `PAY-412-refund-rounds-down-on-partial-captures`.
pub fn branch_name(key: &str, summary: &str) -> String {
    let words: Vec<String> = (summary.split(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mut out = key.to_owned();
    for w in words {
        if out.len() + w.len() + 1 > 60 {
            break;
        }
        out.push('-');
        out.push_str(&w);
    }
    out
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The project is read here, where the tab may be read; the side panel and the bar, drawn by the tab, read it
        // as kept, so the tab is drawn again when it changes.
        let project = self.project_now(cx);
        if project != self.here {
            self.here = project.clone();
            let frame = self.frame.clone();
            cx.defer(move |cx| frame.redraw(cx));
        }
        let typing = self.frame.typing(cx);
        if typing != self.typing {
            self.typing = typing;
            let frame = self.frame.clone();
            cx.defer(move |cx| frame.redraw(cx));
        }
        // The store's board follows the project of the window in front; one behind waits for its turn.
        if window.is_window_active() && self.store.read(cx).here.as_deref() != Some(&project) {
            let store = self.store.clone();
            cx.defer(move |cx| store.update(cx, |s, cx| s.show_project(&project, cx)));
        } else if window.is_window_active()
            && let Some(id) = self.route.as_ref().and_then(places_of::board_of)
            && self.store.read(cx).board.as_ref() != Some(&id)
        {
            // A board's page reads its own board, whatever the store picked meanwhile.
            let store = self.store.clone();
            cx.defer(move |cx| store.update(cx, |s, cx| s.pick_board(id, cx)));
        }
        self.watch_notes(cx);
        let page = match self.issue_key() {
            Some(key) => self.issue_page(key, cx),
            None => self.own_page(cx),
        };
        let viewport = window.viewport_size();
        let workflow = self
            .workflow
            .clone()
            .map(|key| self.workflow_card(&key, viewport, cx));
        div()
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(page)
            .children(workflow)
    }
}

/// A menu of choices at `at` that stays open while they are made, the app's own (the owner, 2026-12-30): Group, Display,
/// Epic. `items` reads what is in force; the released app's menu closes on a pick.
#[cfg(artoo_sdk_7)]
pub fn live_menu(
    frame: &Rc<dyn Frame>,
    at: Point<Pixels>,
    items: impl Fn(&App) -> Vec<Vec<MenuItem>> + 'static,
    cx: &mut App,
) {
    frame.live_menu(at, Rc::new(items), cx);
}
#[cfg(not(artoo_sdk_7))]
pub fn live_menu(
    frame: &Rc<dyn Frame>,
    at: Point<Pixels>,
    items: impl Fn(&App) -> Vec<Vec<MenuItem>> + 'static,
    cx: &mut App,
) {
    // Once the page's own update is over: `items` reads the page.
    let frame = frame.clone();
    cx.defer(move |cx| {
        let items = items(cx);
        frame.menu(at, items, cx)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_is_named_by_the_key_and_the_summary() {
        assert_eq!(
            branch_name("PAY-412", "Refund rounds down on partial captures"),
            "PAY-412-refund-rounds-down-on-partial-captures"
        );
        assert!(branch_name("PAY-1", &"word ".repeat(40)).len() <= 60);
    }

    /// #1: Artoo draws the bar's faces and their popover, and the side panel, inside its own update; a page method that
    /// asks the tab which input has the keyboard there updates it again, and Artoo stops. The page asks once, in its
    /// own render, and everything else reads that answer.
    #[test]
    fn only_the_pages_own_render_asks_the_tab_which_input_types() {
        let sources = [
            ("page.rs", include_str!("page.rs")),
            ("bar.rs", include_str!("bar.rs")),
            ("boards.rs", include_str!("boards.rs")),
            ("board.rs", include_str!("board.rs")),
            ("pop.rs", include_str!("pop.rs")),
            ("issue.rs", include_str!("issue.rs")),
            ("sheet.rs", include_str!("sheet.rs")),
            ("slices.rs", include_str!("slices.rs")),
        ];
        let asked = concat!("frame.", "typing(");
        for (name, text) in sources {
            let n = text.matches(asked).count();
            assert_eq!(
                n,
                usize::from(name == "page.rs"),
                "{name} asks the tab {n} times"
            );
        }
    }
}
