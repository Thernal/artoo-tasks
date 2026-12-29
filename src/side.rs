//! The boards, the space's own page, as the requests' list is Requests' (the owner, 2026-12-03: inside a board, no
//! boards and no filter again): the filter at its head (⌘P), every account's boards under its host — a site not
//! reached saying so, with when its boards were read; a host's right click leaving it —, where each board was left;
//! Drafts at the foot, with how many. A board opens as its own page, staying under the space as a request does.

use crate::keep::KeptSlice;
use crate::model::{Board, BoardId};
use crate::page::{INPUT_BOARDS, Page};
use crate::store::{Read, Store};
use crate::trackers::SiteExt;
use artoo_plugin_sdk::core::textedit::TextEdit;
use artoo_plugin_sdk::gpui::{
    self, AnyElement, App, Context, FontWeight, KeyDownEvent, SharedString, div, prelude::*,
};
use artoo_plugin_sdk::kit::hover::Hover;
use artoo_plugin_sdk::kit::{components, controls, icons, input, keys, px, theme};
use artoo_plugin_sdk::shell::{MenuItem, Typed};

impl Page {
    /// The boards, the space's own page.
    pub fn boards_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let project = self.project().to_owned();
        let filter = filter_field(self, self.typing == Some(INPUT_BOARDS));
        self.store.update(cx, |s, cx| s.read_holds(&project, cx));
        let typed = self.boards_filter.clone();
        let (store, frame) = (self.store.clone(), self.frame.clone());
        let this = cx.entity();
        let s = store.read(cx);
        let sites = s.sites_in(&project);
        let unread = s.unread_in(&project);
        let picked = self.board_pick.clone().or_else(|| s.board.clone());
        let mut body = div().flex().flex_col();
        let yours = only_yours(s, &project, &typed, self.boards_all);
        let switch = switch_of(s, &project, yours, &this);
        match s.boards_in(&project) {
            Some(Read::Done(_)) => {
                // As the tracker lists them (the owner, 2026-11-26).
                let boards = shown_boards(s, &project, &typed, self.boards_all);
                if boards.is_empty() && !typed.trim().is_empty() {
                    body = body.child(
                        div()
                            .px(px(16.))
                            .py(px(10.))
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .child("No board matches"),
                    );
                }
                for site in &sites {
                    let host = site.key().to_owned();
                    let keys = site.caps().project_keys;
                    let bad = unread
                        .iter()
                        .find(|(h, _)| *h == host)
                        .map(|(_, why)| why.clone());
                    // A board of it read before and not again: when it was read.
                    let since = (s.stale.keys())
                        .filter(|b| b.0 == host)
                        .filter_map(|b| s.read_at.get(b).copied())
                        .min()
                        .map(artoo_plugin_sdk::kit::format::clock);
                    let unreached = bad.is_some() || since.is_some();
                    let mine: Vec<_> = boards.iter().filter(|b| b.site == host).collect();
                    // Filtered, or yours alone, a site none of whose boards is left is left out.
                    if mine.is_empty() && (yours || !typed.trim().is_empty()) {
                        continue;
                    }
                    body = body.child(site_head(
                        site,
                        &host,
                        &project,
                        unreached,
                        since,
                        bad.clone(),
                        mine.len(),
                        &store,
                        &frame,
                    ));
                    if mine.is_empty() && bad.is_none() {
                        body = body.child(
                            div()
                                .px(px(16.))
                                .py(px(6.))
                                .text_size(px(12.))
                                .text_color(theme::faint())
                                .child("No boards"),
                        );
                    }
                    for b in mine {
                        let id = b.key();
                        let on = picked.as_ref() == Some(&id);
                        let key = b.project.clone().filter(|_| keys);
                        let left = (s.kept.slices.get(&id).filter(|k| k.count.is_some()))
                            .or_else(|| s.holds.get(&id))
                            .or_else(|| s.kept.slices.get(&id))
                            .and_then(|k| left_on(k, &b.kind));
                        body = body.child(board_row(b, id, on, key, left, &this));
                    }
                }
            }
            Some(Read::Failed(why)) => {
                body = body.child(
                    div()
                        .px(px(16.))
                        .py(px(10.))
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .child(why.clone()),
                );
            }
            _ => {
                body = body.child(
                    div()
                        .px(px(16.))
                        .py(px(10.))
                        .child(controls::skeleton("tasks-boards", 4)),
                )
            }
        }
        let n = s.kept.drafts.len();
        let drafts = artoo_plugin_sdk::kit::row("tasks-drafts-row", false)
            .h(px(32.))
            .gap(px(10.))
            .child(
                icons::icon("pencil")
                    .size(px(14.))
                    .text_color(theme::muted()),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(13.))
                    .text_color(theme::text())
                    .child("Drafts"),
            )
            .when(n > 0, |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme::muted())
                        .child(n.to_string()),
                )
            })
            .tip_two("Drafts", "Kept on this Mac until created")
            .on_click(cx.listener(|p, _, _, cx| p.open_drafts(cx)));
        artoo_plugin_sdk::kit::island()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .px(px(8.))
                    .pt(px(8.))
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(filter))
                    .children(switch),
            )
            .child(
                div()
                    .id("tasks-boards-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.boards_scroll)
                    .px(px(8.))
                    .pb(px(8.))
                    .child(body),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(8.))
                    .py(px(6.))
                    .border_t_1()
                    .border_color(theme::border())
                    .child(drafts),
            )
            .into_any_element()
    }

    /// ↑ ↓ on the boards: the next board picked.
    pub fn step_board(&mut self, down: bool, cx: &mut Context<Self>) {
        let project = self.project().to_owned();
        let order: Vec<BoardId> = shown_boards(
            self.store.read(cx),
            &project,
            &self.boards_filter,
            self.boards_all,
        )
        .iter()
        .map(Board::key)
        .collect();
        let now = self
            .board_pick
            .clone()
            .or_else(|| self.store.read(cx).board.clone());
        let at = now.and_then(|id| order.iter().position(|x| *x == id));
        let next = match (at, down) {
            (Some(i), true) => (i + 1).min(order.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => 0,
        };
        if let Some(id) = order.get(next).cloned() {
            self.board_pick = Some(id);
            cx.notify();
        }
    }
}

/// The first board the boards show, for ↵ with none picked.
pub fn first_board(page: &Page, cx: &App) -> Option<BoardId> {
    let project = page.project().to_owned();
    shown_boards(
        page.store.read(cx),
        &project,
        &page.boards_filter,
        page.boards_all,
    )
    .first()
    .map(Board::key)
}

/// A host's head over its boards: its name, how many, whether it was reached; its right click leaves it.
#[allow(clippy::too_many_arguments)]
fn site_head(
    site: &crate::model::Site,
    host: &str,
    project: &str,
    unreached: bool,
    since: Option<String>,
    bad: Option<String>,
    count: usize,
    store: &gpui::Entity<Store>,
    frame: &std::rc::Rc<dyn artoo_plugin_sdk::shell::Frame>,
) -> impl IntoElement {
    let (leave_store, leave_project, leave_host, leave_frame) = (
        store.clone(),
        project.to_owned(),
        host.to_owned(),
        frame.clone(),
    );
    let host = host.to_owned();
    div()
        .id(SharedString::from(format!("site-{host}")))
        .on_mouse_down(gpui::MouseButton::Right, move |e, _, cx| {
            let (store, project, host) = (
                leave_store.clone(),
                leave_project.clone(),
                leave_host.clone(),
            );
            let words = format!("Stop reading {host} in this project");
            let item = MenuItem::new(words, move |_, cx| {
                store
                    .update(cx, |s, cx| s.link(&project, &host, false, cx))
                    .ok();
            })
            .icon("x");
            let frame = leave_frame.clone();
            let accounts = MenuItem::new("Settings → Accounts", move |_, cx| {
                frame.open_settings(artoo_plugin_sdk::hosts::connect::SETTINGS, cx)
            })
            .icon("settings");
            leave_frame.menu(e.position, vec![vec![item], vec![accounts]], cx);
        })
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .pt(px(12.))
        .pb(px(4.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if unreached {
            theme::warning()
        } else {
            theme::muted()
        })
        .children(unreached.then(|| div().size(px(6.)).rounded_full().bg(theme::warning())))
        .child(div().truncate().child(site.named()))
        .child(
            div()
                .font_weight(FontWeight::NORMAL)
                .text_color(theme::faint())
                .child(count.to_string()),
        )
        .child(div().flex_1())
        .children(since.clone().map(|at| {
            div()
                .flex_none()
                .font_weight(FontWeight::NORMAL)
                .child(format!("Boards from {at}"))
        }))
        .map(|d| {
            let unreached = || format!("Can’t reach {host}");
            match (&since, &bad) {
                (Some(at), _) => d.tip_two(unreached(), format!("Boards from {at}")),
                (None, Some(why)) => d.tip_two(unreached(), why.clone()),
                (None, None) if site.cloud() => d.tip("Jira Cloud"),
                (None, None) => d.tip(site.tracker()),
            }
        })
}

/// A board's row: its glyph, its name, its project's key, where it was left; a click opens its page.
fn board_row(
    b: &Board,
    id: BoardId,
    on: bool,
    key: Option<String>,
    left: Option<Left>,
    page: &gpui::Entity<Page>,
) -> impl IntoElement {
    let page = page.clone();
    let mut tip = b.name.clone();
    if let Some(k) = &key {
        tip = format!("{tip} · {k}");
    }
    if let Some(left) = &left {
        tip = format!("{tip} · {}", left.words());
    }
    artoo_plugin_sdk::kit::row(SharedString::from(format!("board-{}-{}", b.site, b.id)), on)
        .h(px(34.))
        .gap(px(10.))
        .child(crate::look::board_glyph_in(14., theme::muted()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .text_color(theme::text())
                        .child(b.name.clone()),
                )
                // A tracker without project keys (Trello: the board's own short link) shows none.
                .children(key.map(|k| {
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .font_family(theme::code_font())
                        .text_color(theme::faint())
                        .child(k)
                })),
        )
        .children(left.map(|left| {
            div()
                .flex_none()
                .text_size(px(12.))
                .text_color(theme::faint())
                .child(left.short())
        }))
        .tip(tip)
        .on_click(move |_, _, cx| {
            page.update(cx, |p, cx| {
                p.board_pick = Some(id.clone());
                p.open_board(&id, cx);
            })
        })
}

/// The filter over the boards, as Design draws it at the head of Boards: `Filter boards ⌘P` until it is typed in. As
/// Code's Go to file has it, in line with the rows under it (the owner, 2026-12-05: as the other pages' fields).
fn filter_field(p: &Page, typing: bool) -> AnyElement {
    let shown = p.boards_filter.clone();
    // The kit's field, a bar's 28: its edge the accent while it has the keyboard.
    let row = artoo_plugin_sdk::kit::components::field_frame("tasks-boards-filter", typing, 28.)
        .flex_shrink(1.)
        .text_color(theme::faint())
        .child(
            icons::icon("search")
                .size(px(13.))
                .text_color(theme::faint()),
        );
    let row = if !typing && shown.is_empty() {
        row.child(div().flex_1().child("Filter boards"))
            .child(keys::caps("⌘P", keys::On::Plain))
            .tip("Filter boards  ⌘P")
    } else {
        let edit = &p.boards_filter_edit;
        let field = input::field(
            &shown,
            typing,
            "Filter boards",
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
        row.text_color(theme::text()).child(field.flex_1())
    };
    artoo_plugin_sdk::shell::input_box(row, INPUT_BOARDS, &p.frame).into_any_element()
}

/// Whether board `b` is one `typed` finds: every word of it in its name or its project's key, any case.
fn matches(b: &Board, typed: &str) -> bool {
    let hay = format!("{} {}", b.name, b.project.as_deref().unwrap_or_default()).to_lowercase();
    typed
        .split_whitespace()
        .all(|w| hay.contains(&w.to_lowercase()))
}

/// Where a board was left, as its row in Boards says it.
#[derive(Debug, PartialEq)]
struct Left {
    /// The slice's name as the tracker names it; empty for a board without sprints, read whole.
    name: String,
    /// `78 issues`, as of the slice's last read.
    count: Option<String>,
}

impl Left {
    /// Its words beside the board's name: `Sprint 34 · 78 issues`.
    fn short(&self) -> String {
        (!self.name.is_empty())
            .then(|| self.name.clone())
            .into_iter()
            .chain(self.count.clone())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// The tooltip's part: the slice's whole name and its count.
    fn words(&self) -> String {
        let at = match self.name.as_str() {
            "" => None,
            KANBAN => Some(KANBAN.to_owned()),
            slice => Some(format!("opens on {slice}")),
        };
        at.into_iter()
            .chain(self.count.clone())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// What a board without sprints says in a sprint's place.
const KANBAN: &str = "Kanban";

/// `None` for a board never opened, or opened and never counted on a slice without a name: its name alone shows.
fn left_on(kept: &KeptSlice, kind: &str) -> Option<Left> {
    let count = kept
        .count
        .map(|n| format!("{n} {}", if n == 1 { "issue" } else { "issues" }));
    // A board with no sprints says what it is in the sprint's place.
    let name = match kept.name.is_empty() && count.is_some() && kind == "kanban" {
        true => KANBAN.to_owned(),
        false => kept.name.clone(),
    };
    (!name.is_empty() || count.is_some()).then_some(Left { name, count })
}

/// The boards the boards' page shows for project `project` with `typed` in its filter, in its order: by site, as the
/// sites are kept, each site's as the tracker lists them; yours alone unless `all`.
fn shown_boards(s: &Store, project: &str, typed: &str, all: bool) -> Vec<Board> {
    let Some(Read::Done(boards)) = s.boards_in(project) else {
        return Vec::new();
    };
    let yours = only_yours(s, project, typed, all);
    let boards: Vec<Board> = (boards.into_iter())
        .filter(|b| matches(b, typed) && (!yours || s.is_mine(&b.key())))
        .collect();
    (s.sites_in(project).iter())
        .flat_map(|site| (boards.iter()).filter(move |b| b.site == site.key()))
        .cloned()
        .collect()
}

/// Whether the boards listed are yours alone (the owner, 2026-12-29: a big Jira's hundreds hid them): until All is
/// chosen, and while some are; what is typed is looked for in every board.
fn only_yours(s: &Store, project: &str, typed: &str, all: bool) -> bool {
    !all && typed.trim().is_empty() && counts(s, project).0 > 0
}

/// How many of project `project`'s boards are yours, and how many there are.
fn counts(s: &Store, project: &str) -> (usize, usize) {
    match s.boards_in(project) {
        Some(Read::Done(boards)) => (
            boards.iter().filter(|b| s.is_mine(&b.key())).count(),
            boards.len(),
        ),
        _ => (0, 0),
    }
}

/// Yours · All beside the filter; none where it would change nothing.
fn switch_of(
    s: &Store,
    project: &str,
    yours: bool,
    page: &gpui::Entity<Page>,
) -> Option<AnyElement> {
    let (mine, all) = counts(s, project);
    if mine == 0 || mine == all {
        return None;
    }
    let half = |id: &'static str, name: &'static str, n: usize, on: bool| {
        components::segment(id, on)
            .child(components::tab_words(name, Some(n)))
            .on_click({
                let page = page.clone();
                move |_, _, cx| {
                    page.update(cx, |p, cx| {
                        p.boards_all = id == "tasks-boards-all";
                        p.board_pick = None;
                        cx.notify();
                    })
                }
            })
    };
    Some(
        components::segments()
            .child(
                half("tasks-boards-yours", "Yours", mine, yours)
                    .tip_two("Boards with your issues", "And those you opened lately"),
            )
            .child(half("tasks-boards-all", "All", all, !yours))
            .into_any_element(),
    )
}

impl Page {
    /// ⌘P: the boards' filter given the keyboard — from a board's page too, the boards shown for it. False where
    /// there are none (an issue's page, no tracker yet): ⌘P goes on to Search files.
    pub fn filter_boards(&mut self, cx: &mut Context<Self>) -> bool {
        let project = self.project().to_owned();
        if self.issue_key().is_some() || self.store.read(cx).sites_in(&project).is_empty() {
            return false;
        }
        if !self.on_boards() {
            self.open_boards(cx);
        }
        // The filter heads the boards, so it is scrolled away with them.
        self.boards_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.frame.take_keyboard(INPUT_BOARDS, cx);
        cx.notify();
        true
    }

    /// A key in the boards' filter: ↵ opens the board picked, else the first it leaves; esc empties it; ↑ ↓ pick;
    /// ↵ and esc let the keyboard go.
    pub fn boards_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        match event.keystroke.key.as_str() {
            "up" | "down" if !event.keystroke.modifiers.modified() => {
                self.step_board(event.keystroke.key == "down", cx);
                return Typed::Kept;
            }
            _ => {}
        }
        let edit = input::edit(
            &mut self.boards_filter,
            &mut self.boards_filter_edit,
            &event.keystroke,
            cx,
        );
        let left = match edit {
            input::Edit::Escape => None,
            input::Edit::Enter { .. } => {
                let project = self.project().to_owned();
                let shown = shown_boards(
                    self.store.read(cx),
                    &project,
                    &self.boards_filter,
                    self.boards_all,
                );
                (self.board_pick.clone())
                    .filter(|id| shown.iter().any(|b| b.key() == *id))
                    .or_else(|| shown.first().map(Board::key))
            }
            _ => {
                // What is typed picks anew: the first board it leaves.
                self.board_pick = None;
                cx.notify();
                return Typed::Kept;
            }
        };
        self.boards_filter.clear();
        self.boards_filter_edit = TextEdit::new(String::new());
        if let Some(id) = left {
            self.board_pick = Some(id.clone());
            self.open_board(&id, cx);
        }
        cx.notify();
        Typed::Leave
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_is_found_by_every_word_in_its_name_or_its_key() {
        let b = Board {
            name: "Payments".into(),
            project: Some("PAY".into()),
            ..Default::default()
        };
        for typed in ["", "pay", "PAYM", "ments pay", "  "] {
            assert!(matches(&b, typed), "{typed}");
        }
        for typed in ["ledger", "pay ledger"] {
            assert!(!matches(&b, typed), "{typed}");
        }
    }

    #[test]
    fn a_board_shows_where_it_was_left_and_never_opened_its_name_alone() {
        let kept = |name: &str, count| KeptSlice {
            slice: "sprint:34".into(),
            name: name.into(),
            count,
        };
        let sprint = left_on(&kept("Sprint 34", Some(78)), "scrum").unwrap();
        assert_eq!(sprint.count.as_deref(), Some("78 issues"));
        assert_eq!(sprint.words(), "opens on Sprint 34 · 78 issues");
        let whole = left_on(&kept("", Some(1)), "simple").unwrap();
        assert_eq!(
            (whole.name.as_str(), whole.words().as_str()),
            ("", "1 issue")
        );
        assert_eq!(
            left_on(&kept("Backlog", None), "scrum").unwrap().words(),
            "opens on Backlog"
        );
        assert_eq!(left_on(&kept("", None), "kanban"), None);
        let kanban = left_on(&kept("", Some(22)), "kanban").unwrap();
        assert_eq!(kanban.words(), "Kanban · 22 issues");
    }
}
