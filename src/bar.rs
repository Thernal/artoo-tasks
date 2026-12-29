//! The page bar of the Tasks space (`Pages::bar`): a board's name, Mine · All with their counts and the people
//! beside them, the filter, List · Board, `⋯`, Open in its tracker and New task; the drafts' count and New task; an
//! issue's board and key, `⋯` and Open in its tracker.

use crate::board::in_play;
use crate::look;
use crate::model;
use crate::page::{Anchor, Page, PopKind};
use artoo_plugin_sdk::core::route::Route;
use artoo_plugin_sdk::gpui::{
    self, App, Entity, FontWeight, IntoElement, Stateful, div, prelude::*,
};
use artoo_plugin_sdk::kit::components::{self, Kind, Size};
use artoo_plugin_sdk::kit::hover::Hover;
use artoo_plugin_sdk::kit::{controls, fresh, icons, px, theme};
use artoo_plugin_sdk::shell::bar::BarAction;
use artoo_plugin_sdk::shell::{BarParts, MenuItem, PagePath, PathUp};

/// An issue's Open in its tracker in words, as Design's issue page has it (round 75): `↗ Open in Jira`, ⌥⌘J.
fn in_jira_said(url: String) -> BarAction {
    let fold = url.clone();
    let words = format!("Open in {}", crate::trackers::tracker_of(&url));
    BarAction::new(
        "tasks-jira",
        controls::bar_button("tasks-jira", "", "", false)
            .child(
                icons::icon("external")
                    .size(px(14.))
                    .text_color(theme::muted()),
            )
            .child(words.clone())
            .tip("⌥⌘J")
            .on_click(move |_, _, cx| cx.open_url(&url)),
    )
    .folds(MenuItem::new(words, move |_, cx| cx.open_url(&fold)).key("⌥⌘J"))
    .fold_order(2)
}

/// Copy the issue's key (Design's issue page, beside Open in Jira).
fn copy_key(key: String) -> BarAction {
    let fold = key.clone();
    BarAction::new(
        "tasks-copy-key",
        controls::bar_button("tasks-copy-key", "", "", false)
            .w(px(28.))
            .px_0()
            .justify_center()
            .child(icons::icon("copy").size(px(14.)).text_color(theme::muted()))
            .tip(format!("Copy {key}"))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(key.clone()))
            }),
    )
    .folds(MenuItem::new("Copy the key", move |_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(fold.clone()))
    }))
    .fold_order(3)
}

/// Start with an agent, the bar's one filled button on an issue (Design round 95, D1), its menu under it.
fn start(page: &Entity<Page>, key: &str, cx: &mut App) -> BarAction {
    let (p1, p2) = (page.clone(), page.clone());
    let (k1, k2) = (key.to_owned(), key.to_owned());
    let menu = page.update(cx, |p, cx| p.pop_here(&Anchor::Bar, PopKind::Start, cx));
    BarAction::new(
        "tasks-start",
        div()
            .relative()
            .flex_none()
            .child(
                components::button_with(
                    "tasks-start",
                    Kind::Agent,
                    Size::Bar,
                    Some("bot"),
                    "Start with an agent",
                )
                .on_click(move |_, _, cx| p1.update(cx, |p, cx| p.open_start(&k1, cx))),
            )
            .children(menu),
    )
    .folds(MenuItem::new("Start with an agent", move |_, cx| {
        p2.update(cx, |p, cx| p.open_start(&k2, cx))
    }))
    .fold_order(4)
}

/// Connect another tracker to the project.
fn connect(page: &Entity<Page>) -> BarAction {
    let (p1, p2) = (page.clone(), page.clone());
    BarAction::new(
        "tasks-connect",
        controls::bar_button("tasks-connect", "", "", false)
            .w(px(28.))
            .px_0()
            .justify_center()
            .child(icons::icon("plus").size(px(14.)).text_color(theme::muted()))
            .tip("Connect a tracker")
            .on_click(move |_, _, cx| p1.update(cx, |p, cx| p.connect(cx))),
    )
    .folds(MenuItem::new("Connect a tracker", move |_, cx| {
        p2.update(cx, |p, cx| p.connect(cx))
    }))
    .fold_order(3)
}

/// The bar's New task, with Design's plus before its words.
fn new_button() -> Stateful<gpui::Div> {
    use artoo_plugin_sdk::kit::components::{self, Kind, Size};
    components::button("tasks-new", Kind::Primary, Size::Bar)
        .gap(px(6.))
        .child(
            icons::icon("plus")
                .size(px(14.))
                .text_color(theme::on_accent()),
        )
        .child("New task")
}

/// New task, ⌥⌘N.
fn new_task(page: &Entity<Page>) -> BarAction {
    let (p1, p2) = (page.clone(), page.clone());
    BarAction::new(
        "tasks-new",
        new_button()
            .tip("New task  ⌥⌘N")
            .on_click(move |_, _, cx| p1.update(cx, |p, cx| p.open_sheet(None, None, cx))),
    )
    .folds(
        MenuItem::new("New task", move |_, cx| {
            p2.update(cx, |p, cx| p.open_sheet(None, None, cx))
        })
        .key("⌥⌘N"),
    )
    .fold_order(9)
}

pub fn bar(page: &Entity<Page>, route: Option<&Route>, cx: &mut App) -> Option<BarParts> {
    let p = page.read(cx);
    let store = p.store.clone();
    let s = store.read(cx);
    // No tracker yet, or + asking for another: the connect card's page, nothing of a board's over it (Design 151).
    if s.sites_in(p.project()).is_empty() || (p.connecting.is_some() && route.is_none()) {
        return Some(BarParts {
            path: Some(path(Vec::new(), "Tasks", None)),
            ..Default::default()
        });
    }
    let board = s.picked().cloned();
    if let Some(key) = route.and_then(crate::agents::key_of) {
        let url = match s.issue(&key) {
            Some(i) => i.url.clone(),
            None => s
                .site_for(&key)
                .map(|site| format!("{}/browse/{key}", site.url))
                .unwrap_or_default(),
        };
        let s_has_issue = s.issue(&key).is_some();
        // The key alone: the page's head under the bar has its title (the owner, 2026-11-26).
        let mut parts = BarParts {
            path: Some(PagePath {
                // Its kind's glyph before its key, as the board's rows have it (Design round 75, A3).
                lead: s
                    .issue(&key)
                    .map(|i| look::kind_mark(&i.row.kind, i.row.subtask).into_any_element()),
                up: std::iter::once(PathUp::new("Tasks", None))
                    .chain(board.as_ref().map(|b| {
                        PathUp::new(b.name.clone(), Some(crate::agents::board_route(&b.key())))
                    }))
                    .collect(),
                ..path(Vec::new(), &key, None)
            }),
            ..Default::default()
        };
        parts.more = Page::more_items(page, cx);
        // Not before the issue is read: what an agent would start on is not known.
        if s_has_issue && page.read(cx).can_start() {
            parts.actions.push(start(page, &key, cx));
        }
        if !url.is_empty() {
            parts.actions.push(in_jira_said(url));
        }
        parts.actions.push(copy_key(key.clone()));
        return Some(parts);
    }
    // The list's name and count lead its bar (The Design's 128), no New task: a draft is made from New task's sheet.
    if p.drafts {
        let n = s.kept.drafts.len();
        return Some(BarParts {
            path: Some(path(vec!["Tasks".into()], "Drafts", Some(n.to_string()))),
            view: Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child("Drafts"),
                    )
                    .child(div().text_color(theme::faint()).child(n.to_string()))
                    .into_any_element(),
            ),
            ..Default::default()
        });
    }
    if p.on_boards() {
        // The boards: how many, Connect beside New task.
        let n = match s.boards_in(p.project()) {
            Some(crate::store::Read::Done(b)) => Some(b.len().to_string()),
            _ => None,
        };
        let mut parts = BarParts {
            path: Some(path(vec!["Tasks".into()], "Boards", n)),
            ..Default::default()
        };
        parts.actions.push(connect(page));
        parts.actions.push(new_task(page));
        return Some(parts);
    }
    if route.is_none() {
        return Some(work_bar(page, cx));
    }
    let board = board?;
    let me = s.me.get(&board.site).cloned();
    // A board read by slice: the slice's counts as the tracker counts them, else its issues as read.
    let (all_counted, mine_counted) = (s.board_slices())
        .and_then(|sl| Some(sl.counts(sl.view.as_ref()?, s.board_info()?)))
        .unwrap_or_default();
    let (mine_n, all_n) = match s.board_rows() {
        Some(rows) => {
            let play = in_play(rows);
            let top: Vec<_> = play.into_iter().filter(|r| r.parent.is_none()).collect();
            let mine = top
                .iter()
                .filter(|r| {
                    me.as_ref()
                        .is_some_and(|me| r.assignee.as_ref().is_some_and(|a| a.id == me.id))
                })
                .count();
            (mine_counted.or(Some(mine)), all_counted.or(Some(top.len())))
        }
        None => (mine_counted, all_counted),
    };
    let mine = s.mine;
    let backlog =
        (s.board_slices()).is_some_and(|sl| sl.view == Some(crate::slices::SliceId::Backlog));
    let columns = s.kept.view(&board.key()).board;
    let url = s
        .site_of(&board.site)
        .map(|site| model::board_url(&site, &board.id));
    // A count in thousands as The Design writes it: `All 2,123`.
    let count = |n: Option<usize>| {
        n.map(|n| format!(" {}", crate::slices::grouped(n)))
            .unwrap_or_default()
    };
    // While the first read runs, a count not known yet is a tint in its place.
    let reading = s.reading_shown();
    let unknown = |n: Option<usize>| {
        (n.is_none() && reading).then(|| div().ml(px(4.)).child(fresh::tint(px(10.).into(), 12.)))
    };
    let slot = s.slot();
    let (m1, m2) = (page.clone(), page.clone());
    let tabs = controls::group()
        .child(
            controls::chip("tasks-mine", format!("Mine{}", count(mine_n)), mine)
                .flex()
                .items_center()
                .children(unknown(mine_n))
                .tip("Your issues  ⌃⇥")
                .on_click(move |_, _, cx| m1.update(cx, |p, cx| p.set_mine(true, cx))),
        )
        .child(
            controls::chip("tasks-all", format!("All{}", count(all_n)), !mine)
                .flex()
                .items_center()
                .children(unknown(all_n))
                .tip("Everyone’s issues  ⌃⇥")
                .on_click(move |_, _, cx| m2.update(cx, |p, cx| p.set_mine(false, cx))),
        );
    let faces = page.update(cx, |p, cx| p.faces(cx));
    let on_slot = page.clone();
    // Not reached: the band over the list says it, with Retry (`Page::unreached_band`).
    // Current, it says nothing: the title bar says when it was fetched (Design's board bar has none), as the
    // requests' list.
    let slot = slot.filter(|s| {
        !matches!(
            s,
            fresh::Slot::CantReach(_) | fresh::Slot::Updated(_) | fresh::Slot::Kept(_)
        )
    });
    let slot = slot.map(|slot| {
        page.read(cx).fresh.slot(slot, move |action, cx| {
            on_slot.update(cx, |p, cx| p.slot_clicked(action, cx))
        })
    });
    // The sprint shown a pill after Mine · All (Design round 80, A1).
    let lead = page.update(cx, |p, cx| p.bar_lead(cx));
    let group = page.update(cx, |p, cx| p.bar_group(false, cx));
    let short_group = page.update(cx, |p, cx| p.bar_group(true, cx));
    let view = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(tabs)
        .children(lead)
        .children(faces)
        .into_any_element();
    let (v1, v2, v3) = (page.clone(), page.clone(), page.clone());
    // The kit's segmented switch, a bar's 28 in its 1 px frame.
    let layout = artoo_plugin_sdk::kit::components::segments()
        .child(
            layout_chip(
                "tasks-list",
                icons::icon("list").size(px(14.)).text_color(theme::text()),
                !columns,
            )
            .tip("List  V")
            .on_click(move |_, _, cx| v1.update(cx, |p, cx| p.set_columns(false, cx))),
        )
        .child(
            layout_chip("tasks-board", look::board_glyph(14.), columns)
                .tip("Board  V")
                .on_click(move |_, _, cx| v2.update(cx, |p, cx| p.set_columns(true, cx))),
        );
    let mut parts = BarParts {
        path: Some(path(vec!["Tasks".into()], &board.name, None)),
        view: Some(view),
        // The field stands in the bar (the owner, 2026-12-29: a glyph that turned into one surprised). The Backlog's
        // words are asked of Jira, which finds by more than a row shows.
        filter: Some(if backlog {
            "Filter in Jira"
        } else {
            "Filter issues"
        }),
        ..Default::default()
    };
    // How current the board is, at the bar's right as the requests' list has it (the owner, 2026-11-26).
    if let Some(slot) = slot {
        parts.actions.push(BarAction::new("tasks-fresh", slot));
    }
    // Group ▾ before List · Board, as Linear's bar has it (Design round 80, A1), and Display after it (The Design's
    // 165: the filter, Group, Display, List · Board, New task).
    if let Some(group) = group {
        let g = page.clone();
        // The last to go: a list's head with a sprint, faces and the filter has room for no more.
        let mut action = BarAction::new("tasks-group", group)
            .folds(
                MenuItem::new("Group…", move |window, cx| {
                    let at = window.mouse_position();
                    g.update(cx, |p, cx| p.group_menu(Some(at), cx))
                })
                .key("G"),
            )
            .fold_order(2);
        if let Some(short) = short_group {
            action = action.short(short);
        }
        parts.actions.push(action);
        let d = page.clone();
        let folded = page.clone();
        parts.actions.push(
            BarAction::new(
                "tasks-display",
                artoo_plugin_sdk::kit::components::icon_button(
                    "tasks-display",
                    "sliders",
                    artoo_plugin_sdk::kit::components::Size::Bar,
                )
                .tip("Display")
                .on_click(move |e: &gpui::ClickEvent, _, cx| {
                    d.update(cx, |p, cx| p.display_menu(e.position(), cx))
                })
                .into_any_element(),
            )
            // Beside a filter that stands as a field, a list's head has no room for it.
            .folds(MenuItem::new("Display…", move |window, cx| {
                let at = window.mouse_position();
                folded.update(cx, |p, cx| p.display_menu(at, cx))
            })),
        );
    }
    parts.actions.push(
        BarAction::new("tasks-layout", layout)
            .folds(
                MenuItem::new(if columns { "List" } else { "Board" }, move |_, cx| {
                    v3.update(cx, |p, cx| p.toggle_view(cx))
                })
                .key("V"),
            )
            .fold_order(1),
    );
    parts.more = Page::more_items(page, cx);
    // Open in the tracker in ⋯, not a button of the bar: Design's board bar is Group, List · Board and New task.
    if let Some(url) = url {
        let words = format!("Open in {}", crate::trackers::tracker_of(&url));
        parts.more.insert(
            0,
            MenuItem::new(words, move |_, cx| cx.open_url(&url)).key("⌥⌘J"),
        );
    }
    parts.actions.push(new_task(page));
    Some(parts)
}

/// Tasks' own page's bar (Design round 78, A1b): Mine · All with their counts and the faces, the filter, Group ▾, the
/// boards, New task — off when the token reads no board (B4).
fn work_bar(page: &Entity<Page>, cx: &mut App) -> BarParts {
    let p = page.read(cx);
    let boardless = matches!(
        p.store.read(cx).boards_in(p.project()),
        Some(crate::store::Read::Done(b)) if b.is_empty()
    );
    let counts = p.work_counts(cx);
    let mine = p.store.read(cx).mine;
    let count = |n: Option<usize>| n.map(|n| format!(" {n}")).unwrap_or_default();
    let (m1, m2, b1, b2) = (page.clone(), page.clone(), page.clone(), page.clone());
    let tabs = controls::group()
        .child(
            controls::chip(
                "tasks-mine",
                format!("Mine{}", count(counts.map(|c| c.0))),
                mine,
            )
            .tip("Your issues  ⌃⇥")
            .on_click(move |_, _, cx| m1.update(cx, |p, cx| p.set_mine(true, cx))),
        )
        .child(
            controls::chip(
                "tasks-all",
                format!("All{}", count(counts.map(|c| c.1))),
                !mine,
            )
            .tip("Everyone’s issues  ⌃⇥")
            .on_click(move |_, _, cx| m2.update(cx, |p, cx| p.set_mine(false, cx))),
        );
    let boards = controls::bar_button("tasks-boards", "", "", false)
        .w(px(28.))
        .px_0()
        .justify_center()
        // Stacked, not a board's glyph: that one is List · Board's beside it.
        .child(
            icons::icon("layers")
                .size(px(14.))
                .text_color(theme::text()),
        )
        .tip("All boards")
        .on_click(move |_, _, cx| b1.update(cx, |p, cx| p.open_boards(cx)));
    let faces = page.update(cx, |p, cx| p.faces(cx));
    let view = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(tabs)
        .children(faces)
        .into_any_element();
    let (by_state, columns) = (page.read(cx).work_by_state, page.read(cx).work_columns);
    let (v1, v2, v3) = (page.clone(), page.clone(), page.clone());
    // List · Board as a board's bar has it: the open work as rows, or as columns of cards (Design round 78, A1b).
    let layout = artoo_plugin_sdk::kit::components::segments()
        .child(
            layout_chip(
                "tasks-list",
                icons::icon("list").size(px(14.)).text_color(theme::text()),
                !columns,
            )
            .tip("List  V")
            .on_click(move |_, _, cx| v1.update(cx, |p, cx| p.set_columns(false, cx))),
        )
        .child(
            layout_chip("tasks-board", look::board_glyph(14.), columns)
                .tip("Board  V")
                .on_click(move |_, _, cx| v2.update(cx, |p, cx| p.set_columns(true, cx))),
        );
    let group = |short: bool| {
        let g = page.clone();
        look::small_button("tasks-group", "")
            .h(px(28.))
            .children((!short).then_some("Group:"))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(if by_state { "State" } else { "Board" }),
            )
            .child(
                icons::icon("chevron")
                    .size(px(12.))
                    .text_color(theme::muted()),
            )
            .tip("Group by board or state  G")
            .on_click(move |e, _, cx| g.update(cx, |p, cx| p.group_menu(Some(e.position()), cx)))
    };
    let mut parts = BarParts {
        path: Some(path(Vec::new(), "Tasks", None)),
        view: Some(view),
        filter: Some("Filter issues"),
        ..Default::default()
    };
    parts
        .actions
        .push(BarAction::new("tasks-group", group(false)).short(group(true)));
    parts.actions.push(
        BarAction::new("tasks-layout", layout)
            .folds(
                MenuItem::new(if columns { "List" } else { "Board" }, move |_, cx| {
                    v3.update(cx, |p, cx| p.toggle_view(cx))
                })
                .key("V"),
            )
            .fold_order(1),
    );
    parts.actions.push(
        BarAction::new("tasks-boards", boards)
            .folds(MenuItem::new("All boards", move |_, cx| {
                b2.update(cx, |p, cx| p.open_boards(cx))
            }))
            .fold_order(1),
    );
    parts.more = Page::more_items(page, cx);
    parts.actions.push(match boardless {
        true => BarAction::new(
            "tasks-new",
            new_button()
                .opacity(0.5)
                .cursor_default()
                .tip("No board to put it on"),
        ),
        false => new_task(page),
    });
    parts
}

fn path(up: Vec<String>, name: &str, count: Option<String>) -> PagePath {
    PagePath {
        lead: None,
        up: up.into_iter().map(|u| PathUp::new(u, None)).collect(),
        name: name.to_owned(),
        mono: false,
        hover: None,
        count,
        title: None,
    }
}

/// One of the layout pair: the kit's segment, a glyph alone on a 24 px square, its word the tooltip.
fn layout_chip(id: &'static str, glyph: impl IntoElement, on: bool) -> Stateful<gpui::Div> {
    artoo_plugin_sdk::kit::components::segment(id, on)
        .w(px(24.))
        .px(px(0.))
        .child(glyph)
}
