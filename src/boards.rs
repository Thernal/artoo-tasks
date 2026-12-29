//! The board picker (the owner, 2026-12-29: no page of boards; `No board ▾` at the bar's left, before the sprint): the
//! boards of every account the project reads, yours first, found by typing (⌘P); the way back to no board; Drafts and
//! another tracker at its end.

use crate::keep::KeptSlice;
use crate::look;
use crate::model::{Board, BoardId};
use crate::page::{Anchor, Page, PopKind};
use crate::pop::{Act, Body, Lead, PopRow};
use crate::store::{Read, Store};
use crate::trackers::SiteExt;
use artoo_plugin_sdk::gpui::{AnyElement, App, ClickEvent, Context, div, prelude::*};
use artoo_plugin_sdk::kit::hover::Hover;
use artoo_plugin_sdk::kit::{icons, px, theme};

/// How many boards that are not yours the picker draws: a big Jira's hundreds are found by typing.
const MOST: usize = 60;

impl Page {
    /// ⌘P, or the bar's board: the picker opened. False where the bar has none (an issue's page, no tracker yet): ⌘P
    /// goes on to Search files.
    pub fn pick_board(&mut self, cx: &mut Context<Self>) -> bool {
        let project = self.project().to_owned();
        let here = self.on_board() || self.on_work();
        if !here || self.store.read(cx).sites_in(&project).is_empty() {
            return false;
        }
        self.store.update(cx, |s, cx| s.read_holds(&project, cx));
        self.open_pop(PopKind::Boards, Anchor::Boards, "", cx);
        true
    }

    /// The board on screen, `None` on Tasks' own page.
    fn board_here<'a>(&self, s: &'a Store) -> Option<&'a Board> {
        s.picked().filter(|_| self.on_board())
    }

    /// What leads the bar: the board on screen and ▾, `No board` on Tasks' own page.
    pub fn board_pill(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let open = self.pop_at(&Anchor::Boards, PopKind::Boards);
        let name = self.board_here(self.store.read(cx)).map(|b| b.name.clone());
        crate::issue::pill_ctl("tasks-board-picker", open)
            .min_w_0()
            .flex_shrink(1.)
            .text_size(px(12.5))
            .when(open, |d| d.bg(theme::overlay(7)))
            .child(look::board_glyph_in(14., theme::faint()))
            .child(
                div()
                    .max_w(px(180.))
                    .truncate()
                    .map(|d| match &name {
                        Some(_) => d.text_color(theme::text()),
                        None => d.text_color(theme::muted()),
                    })
                    .child(name.clone().unwrap_or_else(|| "No board".into())),
            )
            .child(
                icons::icon("chevron")
                    .size(px(14.))
                    .text_color(theme::faint()),
            )
            // Open, the menu says it.
            .when(!open, |d| {
                d.tip(match name {
                    Some(name) => format!("{name}\nPick a board  ⌘P"),
                    None => "Pick a board  ⌘P".into(),
                })
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.pick_board(cx);
            }))
            .children(self.pop_here(&Anchor::Boards, PopKind::Boards, cx))
            .into_any_element()
    }

    /// The picker's rows with `typed` in its field.
    pub fn board_rows(&self, typed: &str, cx: &App) -> Body {
        let s = self.store.read(cx);
        let project = self.project();
        let here = self.board_here(s).map(Board::key);
        let finding = !typed.trim().is_empty();
        let mut rows = Vec::new();
        if here.is_some() && !finding {
            let mut r = PopRow::new(Lead::Icon("layers"), "No board", Act::Board(None));
            r.tip = Some("The open work on every board".into());
            rows.push(r);
        }
        let mut reading = false;
        match s.boards_in(project) {
            Some(Read::Done(boards)) => {
                let (yours, others) = listed(s, project, boards, typed);
                let row = |b: &Board| self.board_row(s, b, here.as_ref());
                for (i, b) in yours.iter().enumerate() {
                    let mut r = row(b);
                    r.head = (i == 0).then(|| "Yours".to_owned());
                    rows.push(r);
                }
                let sites = s.sites_in(project);
                let mut last = None;
                for b in others.iter().take(MOST) {
                    let mut r = row(b);
                    if last != Some(&b.site) {
                        let site = sites.iter().find(|x| x.key() == b.site);
                        r.head = match site.filter(|_| sites.len() > 1) {
                            Some(site) => Some(site.named().to_string()),
                            None => (!yours.is_empty()).then(|| "Other boards".to_owned()),
                        };
                        last = Some(&b.site);
                    }
                    rows.push(r);
                }
                if let Some(more) = others.len().checked_sub(MOST).filter(|n| *n > 0) {
                    let words = format!("{more} more: type to find one");
                    rows.push(PopRow::new(Lead::None, words, Act::Nothing));
                }
                if finding && yours.is_empty() && others.is_empty() {
                    rows.push(PopRow::new(Lead::None, "No board matches", Act::Nothing));
                }
            }
            Some(Read::Failed(why)) => {
                let mut r = PopRow::new(
                    Lead::Icon("triangle-alert"),
                    "Can’t read the boards",
                    Act::Nothing,
                );
                r.tip = Some(why);
                rows.push(r);
            }
            _ => reading = true,
        }
        if !finding {
            // An account not reached: its boards are those kept from before, or none.
            for (host, why) in s.unread_in(project) {
                let words = format!("Can’t reach {host}");
                let mut r = PopRow::new(Lead::Icon("triangle-alert"), words, Act::Nothing);
                r.tip = Some(why);
                rows.push(r);
            }
            let drafts = s.kept.drafts.len();
            let mut connect = PopRow::new(Lead::Icon("plus"), "Connect a tracker…", Act::Connect);
            connect.rule = drafts == 0;
            if drafts > 0 {
                let mut r = PopRow::new(Lead::Icon("pencil"), "Drafts", Act::Drafts);
                r.hint = Some(drafts.to_string());
                r.rule = true;
                rows.push(r);
            }
            rows.push(connect);
        }
        Body {
            title: String::new(),
            filter: Some("Find a board…".into()),
            rows,
            foot: None,
            reading,
            link: None,
        }
    }

    /// Board `b`'s row: its name, its project's key, how many issues it holds.
    fn board_row(&self, s: &Store, b: &Board, here: Option<&BoardId>) -> PopRow {
        let id = b.key();
        // A tracker without project keys (Trello: the board's own short link) shows none.
        let keys = s
            .site_of(&b.site)
            .is_some_and(|site| site.caps().project_keys);
        let left = (s.kept.slices.get(&id).filter(|k| k.count.is_some()))
            .or_else(|| s.holds.get(&id))
            .or_else(|| s.kept.slices.get(&id))
            .and_then(|k| left_on(k, &b.kind));
        let mut r = PopRow::new(Lead::Board, b.name.clone(), Act::Board(Some(id.clone())));
        r.sub = b.project.clone().filter(|_| keys);
        r.tip = Some(match &left {
            Some(left) => format!("{} · {}", b.name, left.words()),
            None => b.name.clone(),
        });
        r.hint = left.and_then(|l| l.count);
        r.checked = here == Some(&id);
        r
    }
}

/// Project `project`'s boards that `typed` finds, yours (those with an issue of yours, or opened lately: the owner,
/// 2026-12-29: a big Jira's hundreds hid them) and the rest: by site, as the sites are kept, each site's as the
/// tracker lists them.
fn listed(s: &Store, project: &str, boards: Vec<Board>, typed: &str) -> (Vec<Board>, Vec<Board>) {
    let found: Vec<Board> = (boards.into_iter()).filter(|b| matches(b, typed)).collect();
    (s.sites_in(project).iter())
        .flat_map(|site| (found.iter()).filter(move |b| b.site == site.key()))
        .cloned()
        .partition(|b| s.is_mine(&b.key()))
}

/// The first board the picker lists: a snapshot's, with none picked.
pub fn first_board(page: &Page, cx: &App) -> Option<BoardId> {
    let s = page.store.read(cx);
    let Some(Read::Done(boards)) = s.boards_in(page.project()) else {
        return None;
    };
    let (yours, others) = listed(s, page.project(), boards, "");
    yours.first().or(others.first()).map(Board::key)
}

/// Whether board `b` is one `typed` finds: every word of it in its name or its project's key, any case.
fn matches(b: &Board, typed: &str) -> bool {
    let hay = format!("{} {}", b.name, b.project.as_deref().unwrap_or_default()).to_lowercase();
    typed
        .split_whitespace()
        .all(|w| hay.contains(&w.to_lowercase()))
}

/// Where a board was left, as its row says it.
#[derive(Debug, PartialEq)]
struct Left {
    /// The slice's name as the tracker names it; empty for a board without sprints, read whole.
    name: String,
    /// `78 issues`, as of the slice's last read.
    count: Option<String>,
}

impl Left {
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
