//! Tasks' own page (Design round 78, A1b): the open work on every board of the project, yours or everyone's as Mine ·
//! All says, a group a board, its head opening the board, the issue picked previewed beside it as a board's is. The
//! boards themselves are a page of their own (`tasks.boards`), opened from here.

use crate::board::{Head, Shelf, Shown};
use crate::keep::Group;
use crate::look;
use crate::model::{Board, Row};
use crate::page::Page;
use crate::store::{Read, Store};
use artoo_plugin_sdk::gpui::{AnyElement, App, ClickEvent, Context, IntoElement, div, prelude::*};
use artoo_plugin_sdk::kit::controls;
use std::rc::Rc;

/// Whether row `r` of site `host` is the token's own.
fn yours(s: &Store, host: &str, r: &Row) -> bool {
    (s.me.get(host)).is_some_and(|me| r.assignee.as_ref().is_some_and(|p| p.id == me.id))
}

/// The board of `boards` row `r` of site `host` is on: its project's on Jira, its board's own on Trello.
fn home<'a>(boards: &'a [Board], host: &str, r: &Row) -> Option<&'a Board> {
    (boards.iter()).find(|b| {
        b.site == host && (b.project.as_deref() == Some(r.project.as_str()) || b.id == r.project)
    })
}

/// The kinds of state across the boards, as their trackers sort them: a category and the words for it.
const KINDS: [(&str, &str); 3] = [
    ("new", "To do"),
    ("indeterminate", "In progress"),
    ("done", "Done"),
];

/// Whether row `r` is in the kind of `category`: an unknown category is To do's.
fn of_kind(r: &Row, category: &str) -> bool {
    match category {
        "new" => !matches!(r.state.category.as_str(), "indeterminate" | "done"),
        c => r.state.category == c,
    }
}

/// The rows kept, grouped by their state's kind across the boards — To do, In progress, then Done — each kind's rows
/// in the order read; a kind with none is left out, unless `all` (as columns, standing empty as a board's do) and it
/// is one open work can be in: Done stands only with a row in it, the page being your open work.
fn kinds(rows: &[(String, Row)], all: bool) -> Vec<Shelf> {
    (KINDS.into_iter())
        .filter_map(|(category, name)| {
            let on: Vec<Row> = (rows.iter())
                .filter(|(_, r)| of_kind(r, category))
                .map(|(_, r)| r.clone())
                .collect();
            ((all && category != "done") || !on.is_empty()).then(|| Shelf {
                id: format!("work-state-{category}"),
                head: Head::State {
                    name: name.to_owned(),
                    state: crate::model::State {
                        name: name.to_owned(),
                        category: category.to_owned(),
                        ..Default::default()
                    },
                },
                rows: on,
            })
        })
        .collect()
}

/// The columns of Tasks' own page as a board: a kind of state each, holding the states the rows kept are in, so a
/// board's lanes sort the cards into them (`BoardInfo::column_of`); Done only with a row in it, as `kinds` has it.
pub fn kinds_info(rows: &[(String, Row)]) -> crate::model::BoardInfo {
    crate::model::BoardInfo {
        columns: (KINDS.into_iter())
            .filter(|(category, _)| {
                *category != "done" || rows.iter().any(|(_, r)| of_kind(r, category))
            })
            .map(|(category, name)| {
                let mut states: Vec<String> = (rows.iter())
                    .filter(|(_, r)| of_kind(r, category))
                    .map(|(_, r)| r.state.id.clone())
                    .collect();
                states.sort();
                states.dedup();
                crate::model::Column {
                    name: name.to_owned(),
                    states,
                }
            })
            .collect(),
        ..Default::default()
    }
}

/// The rows kept, grouped by the board each is on, in the boards' order; a board with none of them is left out.
pub fn shelves(boards: &[Board], rows: &[(String, Row)]) -> Vec<Shelf> {
    (boards.iter())
        .filter_map(|board| {
            let on: Vec<Row> = (rows.iter())
                .filter(|(host, r)| home(boards, host, r) == Some(board))
                .map(|(_, r)| r.clone())
                .collect();
            (!on.is_empty()).then(|| Shelf {
                id: format!("work-{}-{}", board.site, board.id),
                head: Head::Board {
                    board: board.clone(),
                },
                rows: on,
            })
        })
        .collect()
}

impl Page {
    /// Tasks' own page is shown: no page of the space opened.
    pub fn on_work(&self) -> bool {
        self.route.is_none() && !self.drafts
    }

    /// Mine and All on Tasks' own page: how many open issues are yours and how many in all. Read from the store alone,
    /// as the bar is drawn while the window is. `None` until they are read.
    pub fn work_counts(&self, cx: &App) -> Option<(usize, usize)> {
        let s = self.store.read(cx);
        let rows = s.work.get(self.project())?.done()?;
        let mine = rows.iter().filter(|(h, r)| yours(s, h, r)).count();
        Some((mine, rows.len()))
    }

    /// The open work as Tasks' own page shows it: the issues Mine · All and the filter keep, grouped by board. `None`
    /// until it is read.
    pub(crate) fn work_shown(&self, cx: &App) -> Option<Shown> {
        let s = self.store.read(cx);
        let project = self.project();
        let Some(Read::Done(boards)) = s.boards_in(project) else {
            return None;
        };
        let rows = s.work.get(project)?.done()?;
        let words = self.frame.filter(cx);
        // Mine · All, the faces picked and the filter's words, as on a board.
        let kept: Vec<(String, Row)> = (rows.iter())
            .filter(|(h, r)| {
                (!s.mine || yours(s, h, r))
                    && (s.faces.is_empty() || crate::board::picked(r, &s.faces))
                    && (words.is_empty() || r.matches(&words))
            })
            .cloned()
            .collect();
        let host = (s.sites_in(project).first()).map_or_else(String::new, |x| x.key().to_owned());
        Some(Shown {
            me: s.me.get(&host).cloned(),
            host,
            slice: None,
            parts: Vec::new(),
            ranked: None,
            empty: None,
            board_name: "Tasks".into(),
            // As columns, each kind of state one (List · Board, Design round 78, A1b).
            info: match self.work_columns {
                true => kinds_info(&kept),
                false => Default::default(),
            },
            shelves: match self.work_by_state {
                true => kinds(&kept, self.work_columns),
                false => shelves(&boards, &kept),
            },
            count: kept.len(),
            all: kept.into_iter().map(|(_, r)| r).collect(),
            // Grouped by board: neither by state nor by epic, so a row says both (Design round 78, A1); by state, its
            // group says it.
            group: match self.work_by_state {
                true => Group::State,
                false => Group::Story,
            },
            columns: self.work_columns,
            subtasks: 0,
            people_picked: Vec::new(),
        })
    }

    /// Tasks' own page: the open work beside the issue picked; while it is first read, its rows in tints.
    pub(crate) fn work_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let project = self.project().to_owned();
        let read = self.store.read(cx).work.get(&project).map(|w| match w {
            Read::Failed(why) => Err(why.clone()),
            Read::Done(_) => Ok(true),
            Read::Reading => Ok(false),
        });
        let (store, again) = (self.store.clone(), project.clone());
        if read.is_none() {
            cx.defer(move |cx| store.update(cx, |s, cx| s.read_work(&project, cx)));
        }
        let shown = match read {
            Some(Err(why)) => {
                return (self.page_frame_own())
                    .child(look::not_read(
                        "tasks-work-again",
                        "Can’t read the open work".into(),
                        why,
                        cx.listener(move |this, _, _, cx| {
                            this.store.update(cx, |s, cx| s.read_work(&again, cx))
                        }),
                    ))
                    .into_any_element();
            }
            Some(Ok(true)) => self.work_shown(cx),
            _ => None,
        };
        let Some(shown) = shown else {
            return (self.page_frame_own())
                .child(crate::board::skeleton_in_page("tasks-work", 6))
                .into_any_element();
        };
        let (mine, all) = self.work_counts(cx).unwrap_or_default();
        if shown.shelves.iter().all(|s| s.rows.is_empty()) {
            let mine_only = self.store.read(cx).mine && mine == 0 && all > 0;
            let (title, words, action) = match (all, mine_only) {
                (0, _) => (
                    "Nothing open on the boards",
                    "Every issue on them is done".to_owned(),
                    self.boards_link(cx),
                ),
                (_, true) => (
                    "Nothing of yours on a board",
                    format!("{all} open, someone else’s or no one’s"),
                    controls::row_button("tasks-work-all", format!("Show all {all}"))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.set_mine(false, cx)),
                        )
                        .into_any_element(),
                ),
                _ => (
                    "No issue matches",
                    "Nothing open has these words".to_owned(),
                    self.boards_link(cx),
                ),
            };
            return (self.page_frame_own())
                .child(controls::empty_state(
                    crate::look::TASKS_ICON,
                    title.into(),
                    words,
                    Some(action),
                ))
                .into_any_element();
        }
        // As columns: To do, In progress and Done side by side, grouped by board a lane for each; no card moves
        // between them here, its board's columns being its own.
        if shown.columns {
            let shown = Rc::new(shown);
            return (self.page_frame_own())
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(self.columns(shown, cx)),
                )
                .into_any_element();
        }
        let order = shown.order(&|id| self.folded(id));
        if (self.pick.as_ref()).is_none_or(|k| !order.contains(k)) {
            self.pick = order.first().cloned();
        }
        let shown = Rc::new(shown);
        let list = (self.list_frame())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.list_body(shown.clone(), cx)),
            )
            .into_any_element();
        let preview = self.preview(&shown, cx);
        self.frame.list_page(list, preview, cx)
    }

    /// The boards' page, from where Tasks' own page has nothing to list.
    fn boards_link(&self, cx: &mut Context<Self>) -> AnyElement {
        controls::row_button("tasks-work-boards", "All boards")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_boards(cx)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(id: &str, site: &str, project: Option<&str>) -> Board {
        Board {
            id: id.into(),
            name: format!("Board {id}"),
            site: site.into(),
            project: project.map(str::to_owned),
            kind: String::new(),
        }
    }

    #[test]
    fn as_columns_the_open_kinds_stand_and_hold_the_states_their_rows_are_in() {
        let at = |key: &str, id: &str, category: &str| {
            let mut r = row(key, "PAY");
            (r.state.id, r.state.category) = (id.into(), category.into());
            ("acme.atlassian.net".to_owned(), r)
        };
        let rows = vec![
            at("PAY-1", "3", "indeterminate"),
            at("LED-2", "1", "new"),
            at("PAY-3", "7", ""),
            at("LED-4", "3", "indeterminate"),
        ];
        let info = kinds_info(&rows);
        let columns: Vec<(&str, Vec<&str>)> = (info.columns.iter())
            .map(|c| {
                (
                    c.name.as_str(),
                    c.states.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            columns,
            vec![("To do", vec!["1", "7"]), ("In progress", vec!["3"])]
        );
        // Grouped by state: To do and In progress stand, empty or not; Done only with a row in it.
        let heads: Vec<usize> = kinds(&rows[..1], true)
            .iter()
            .map(|s| s.rows.len())
            .collect();
        assert_eq!(heads, vec![0, 1]);
        let done = vec![at("PAY-9", "9", "done")];
        let names: Vec<String> = (kinds_info(&done).columns.into_iter())
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["To do", "In progress", "Done"]);
    }

    fn row(key: &str, project: &str) -> Row {
        Row {
            key: key.into(),
            project: project.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_work_is_grouped_by_board_in_the_boards_order() {
        let boards = vec![
            board("7", "acme.atlassian.net", Some("PAY")),
            board("8", "acme.atlassian.net", Some("LED")),
            board("9", "acme.atlassian.net", Some("PLAT")),
            board("kZ3", "trello.com", Some("kZ3")),
        ];
        let rows = vec![
            ("acme.atlassian.net".to_owned(), row("LED-77", "LED")),
            ("acme.atlassian.net".to_owned(), row("PAY-412", "PAY")),
            ("trello.com".to_owned(), row("#31", "kZ3")),
            ("acme.atlassian.net".to_owned(), row("PAY-409", "PAY")),
            // A project with no board of the project's: on no shelf.
            ("acme.atlassian.net".to_owned(), row("OPS-1", "OPS")),
        ];
        let got: Vec<(String, Vec<String>)> = shelves(&boards, &rows)
            .into_iter()
            .map(|s| {
                let Head::Board { board } = s.head else {
                    panic!("a board's head")
                };
                (board.id, s.rows.into_iter().map(|r| r.key).collect())
            })
            .collect();
        let want = vec![
            (
                "7".to_owned(),
                vec!["PAY-412".to_owned(), "PAY-409".to_owned()],
            ),
            ("8".to_owned(), vec!["LED-77".to_owned()]),
            ("kZ3".to_owned(), vec!["#31".to_owned()]),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn by_state_the_work_is_to_do_then_in_progress_across_the_boards() {
        let at = |key: &str, category: &str| {
            let mut r = row(key, "PAY");
            r.state.category = category.into();
            ("acme.atlassian.net".to_owned(), r)
        };
        let rows = vec![
            at("PAY-1", "indeterminate"),
            at("LED-2", "new"),
            at("PAY-3", ""),
            at("LED-4", "indeterminate"),
        ];
        let got: Vec<(String, Vec<String>)> = kinds(&rows, false)
            .into_iter()
            .map(|s| {
                let Head::State { name, .. } = s.head else {
                    panic!("a state's head")
                };
                (name, s.rows.into_iter().map(|r| r.key).collect())
            })
            .collect();
        let keys = |k: &[&str]| k.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            got,
            vec![
                ("To do".to_owned(), keys(&["LED-2", "PAY-3"])),
                ("In progress".to_owned(), keys(&["PAY-1", "LED-4"])),
            ]
        );
    }
}
