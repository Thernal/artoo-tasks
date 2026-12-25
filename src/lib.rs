//! Task management for Artoo, its first stage: a tracker's boards and issues as the Tasks space, read from Jira,
//! Trello, or a tracker another plugin adds through the contract (`api/`, `trackers`); a
//! note for your agent on a paragraph of an issue or on a board as it is filtered; tools agents call for an issue or
//! a search; issues moved, assigned, edited, commented on, linked and made, a write at a time, on your act.
//!
//! The accounts are named in `<data>/plugins/artoo-tasks/accounts.txt` (`https://jira.example.com`, an email after
//! it for Jira Cloud), a line each, each one's token in `~/.config/tokens/<key>` (the host, or `host~name` for a
//! second account on one site); which of them a project's space reads, by key, in `projects.txt` beside it (`links`).
//! An older build's `trackers.txt` is carried over once and left as it was.

mod accounts;
mod agents;
mod bar;
mod board;
mod cache;
mod connect;
mod flights;
mod fresh;
mod glyphs;
mod held;
mod issue;
mod jira;
mod keep;
mod keys;
mod lines;
mod links;
mod look;
mod model;
mod news;
mod page;
mod pop;
mod search;
mod sheet;
mod side;
mod slices;
mod start;
mod store;
mod trackers;
mod trello;
mod work;

/// The model's text: Jira's wiki markup, and markdown.
use artoo_tasks_api::wiki;

use artoo_plugin_sdk::core::route::Route;
use artoo_plugin_sdk::gpui::{self, App, AppContext, ClipboardItem, Context, Entity, prelude::*};
use artoo_plugin_sdk::kit::{icons, px, theme};
use artoo_plugin_sdk::shell::spaces::{self, Space, SpaceInfo};
use artoo_plugin_sdk::shell::{
    Action, Input, ItemRow, Link, ListKeys, Menu, Overlay, PagePath, Pages, Parts, PathUp, Screen,
    Typed, add_action, add_parts, when,
};
use artoo_plugin_sdk::{self as sdk, Meta};
use page::{Anchor, Page};
use slices::SliceId;
use std::rc::Rc;

gpui::actions!(
    artoo_tasks,
    [
        GoToTasks,
        NoteOnBoard,
        NewTask,
        MoveIssue,
        AssignIssue,
        AssignToMe,
        ChangeEpic,
        EditIssue,
        LinkIssue,
        AddSubtask,
        ToggleLayout,
        GroupBy,
        OpenInTracker,
        ReadAgain,
        NoteHere,
        Reply,
        CopyBranch,
        OpenNews,
        OpenKey,
        SearchTasks,
        UndoAssign,
        FilterBoards,
        PickSprint,
        MoveToSprint,
        SprintField,
        UndoSprint,
        ShowRefused,
    ]
);

/// The space's own keys: bare letters while nothing is typed, in the Tasks space alone.
const HERE: &str = "Workspace && !Typing && space == tasks";
/// ⌘ and ⌥ keys in the Tasks space, typing or not.
const SPACE_KEYS: &str = "Workspace && space == tasks";

sdk::plugin!(
    Meta {
        id: env!("CARGO_PKG_NAME"),
        name: "Tasks",
        version: env!("CARGO_PKG_VERSION"),
        repository: env!("CARGO_PKG_REPOSITORY"),
        provides: &[],
        requires: &[],
    },
    install
);

/// The space's commands: `(id, act, words, key, when)`, in ⌘K's order.
fn commands() -> Vec<Action> {
    fn a(
        id: &'static str,
        act: Box<dyn gpui::Action>,
        words: &'static str,
        key: &'static str,
        when: &'static str,
    ) -> Action {
        Action {
            act,
            ..Action::new(id, GoToTasks)
        }
        .words(words)
        .key(key, when)
    }
    vec![
        a(
            "tasks.new",
            Box::new(NewTask),
            "New task…",
            "alt-cmd-n",
            SPACE_KEYS,
        )
        .order(37),
        a(
            "tasks.move",
            Box::new(MoveIssue),
            "Move to…",
            "alt-s",
            SPACE_KEYS,
        )
        .here("Move to…")
        .order(38),
        a("tasks.assign", Box::new(AssignIssue), "Assign…", "a", HERE)
            .here("Assign…")
            .order(39),
        a(
            "tasks.assign-me",
            Box::new(AssignToMe),
            "Assign to me",
            "i",
            HERE,
        )
        .here("Assign to me")
        .order(40),
        a(
            "tasks.epic",
            Box::new(ChangeEpic),
            "Change the epic…",
            "shift-e",
            HERE,
        )
        .here("Change the epic…")
        .order(41),
        a(
            "tasks.edit",
            Box::new(EditIssue),
            "Edit the description",
            "e",
            HERE,
        )
        .here("Edit the description")
        .order(42),
        a(
            "tasks.link",
            Box::new(LinkIssue),
            "Link an issue…",
            "l",
            HERE,
        )
        .here("Link an issue…")
        .order(43),
        a(
            "tasks.subtask",
            Box::new(AddSubtask),
            "Add a sub-task",
            "n",
            HERE,
        )
        .here("Add a sub-task")
        .order(44),
        a(
            "tasks.layout",
            Box::new(ToggleLayout),
            "List or Board",
            "v",
            HERE,
        )
        .here("List or Board")
        .order(45),
        a("tasks.group", Box::new(GroupBy), "Group by…", "g", HERE)
            .here("Group by…")
            .order(46),
        // S, a letter as G and V are: ⌥S is the issue's Move to.
        a(
            "tasks.sprint",
            Box::new(PickSprint),
            "Pick a sprint…",
            "s",
            HERE,
        )
        .here("Pick a sprint…")
        .order(46),
        // M and ⌥M: the issue's sprint, from its row or from the preview; ⌥S is its state.
        a(
            "tasks.move-sprint",
            Box::new(MoveToSprint),
            "Move to a sprint…",
            "m",
            HERE,
        )
        .here("Move to a sprint…")
        .order(38),
        a(
            "tasks.sprint-field",
            Box::new(SprintField),
            "Change the sprint…",
            "alt-m",
            SPACE_KEYS,
        )
        .order(38),
        a(
            "tasks.tracker",
            Box::new(OpenInTracker),
            "Open in the tracker",
            "alt-cmd-j",
            SPACE_KEYS,
        )
        .here("Open in the tracker")
        .order(47),
        a(
            "tasks.read",
            Box::new(ReadAgain),
            "Read the tracker again",
            "cmd-r",
            SPACE_KEYS,
        )
        .order(48),
        a(
            "tasks.note",
            Box::new(NoteHere),
            "Note for an agent…",
            "c",
            HERE,
        )
        .here("Note for an agent…")
        .order(49),
        a(
            "tasks.reply",
            Box::new(Reply),
            "Reply to the last comment",
            "r",
            HERE,
        )
        .here("Reply")
        .order(50),
        // No key of its own: ⇧⌘B is ⌘K's Branches everywhere, the Tasks space too.
        Action {
            act: Box::new(CopyBranch),
            ..Action::new("tasks.copy-branch", GoToTasks)
        }
        .words("Copy a branch name for the issue")
        .order(52),
        // ⌘P is the tab's Search files: in the Tasks space, its boards beside, it filters them; else it goes on to
        // Search files.
        Action {
            act: Box::new(FilterBoards),
            ..Action::new("tasks.filter-boards", GoToTasks)
        }
        .words("Filter boards")
        .key("cmd-p", SPACE_KEYS)
        .order(53),
    ]
}

/// Whether `view`'s input is open, as the shell asks it: also while `view` draws (`Frame::typing`), when `view` cannot
/// be read. The answer is noted each time `view` changes.
pub(crate) fn kept_open<T: 'static>(
    view: &Entity<T>,
    open: fn(&T) -> bool,
    cx: &mut App,
) -> Rc<dyn Fn(&App) -> bool> {
    let kept = Rc::new(std::cell::Cell::new(open(view.read(cx))));
    let noted = kept.clone();
    cx.observe(view, move |v, cx| noted.set(open(v.read(cx))))
        .detach();
    Rc::new(move |_| kept.get())
}

fn install(cx: &mut App) {
    glyphs::add();
    spaces::add(
        cx,
        SpaceInfo {
            space: Space(page::SPACE),
            label: "Tasks",
            // The design's glyph for Tasks (the owner, 2026-11-27).
            icon: crate::look::TASKS_ICON,
            order: 50,
            go: "tasks.space",
        },
    );
    add_action(
        cx,
        Action::new("tasks.space", GoToTasks)
            .words("Tasks")
            .order(35)
            .key("ctrl-cmd-5", when::TAB)
            .menu(Menu::Go, "Tasks"),
    );
    add_action(
        cx,
        Action::new("tasks.board-note", NoteOnBoard)
            .words("Note for an agent on the board")
            .order(36),
    );
    for action in commands() {
        add_action(cx, action);
    }
    add_action(
        cx,
        Action::new("tasks.search", SearchTasks)
            .words("Search issues")
            .heading(artoo_plugin_sdk::shell::Heading::Find),
    );
    agents::add_tools(cx);
    agents::add_places(cx);
    news::offer(cx);
    keys::offer(cx);
    add_parts(cx, |frame, window, cx| {
        let store = store::get(cx);
        let view = cx.new(|cx| Page::new(store.clone(), frame.clone(), cx));
        view.update(cx, |_, cx| {
            cx.observe_window_activation(window, |p, window, cx| {
                p.window_front(window.is_window_active(), cx)
            })
            .detach()
        });
        let goes = frame.clone();
        let (path_store, row_store, link_store) = (store.clone(), store.clone(), store.clone());
        let (shows, bar_view, here_view) = (view.clone(), view.clone(), view.clone());
        let (note_frame, note_view) = (frame.clone(), view.clone());
        let (step_view, open_view) = (view.clone(), view.clone());
        let (accounts_rows, accounts_input, accounts) =
            accounts::parts(store.clone(), frame.clone(), cx);
        view.update(cx, |p, cx| {
            cx.observe(&accounts, |_, _, cx| cx.notify()).detach();
            p.accounts = Some(accounts);
        });
        news::install_in(&store, &frame, cx);
        let (news_store, news_frame) = (store.clone(), frame.clone());
        let searching = frame.clone();
        let (key_frame, key_store) = (frame.clone(), store.clone());
        let (sheet_key, sheet_close) = (view.clone(), view.clone());
        let overlay = Overlay {
            view: artoo_plugin_sdk::shell::settings::row_view(view.clone(), Page::sheet_card, cx),
            open: view.read(cx).sheet_shown.clone(),
            key: Rc::new(move |event, _, cx| sheet_key.update(cx, |p, cx| p.sheet_key(event, cx))),
            close: Rc::new(move |cx| sheet_close.update(cx, |p, cx| p.close_sheet(cx))),
            poll: None,
        };
        let on = |act: fn(&mut Page, &mut Context<Page>)| -> artoo_plugin_sdk::shell::Run {
            let page = view.clone();
            Rc::new(move |_, cx| page.update(cx, act))
        };
        let mut actions: Vec<(Box<dyn gpui::Action>, artoo_plugin_sdk::shell::Run)> = vec![
            (
                Box::new(GoToTasks),
                Rc::new(move |_, cx| goes.go_space(page::SPACE, cx)),
            ),
            (
                Box::new(SearchTasks),
                Rc::new(move |_, cx| searching.search(search::SCOPE, cx)),
            ),
            (
                Box::new(OpenNews),
                Rc::new(move |_, cx| {
                    let last = news_store.read(cx).news_last.clone();
                    if let Some((host, key)) = last {
                        news_frame.open(agents::issue_route(&key, Some(&host)), cx);
                    }
                }),
            ),
            (
                Box::new(OpenKey),
                Rc::new(move |_, cx| {
                    let Some(key) = keys::take_clicked(cx) else {
                        return;
                    };
                    let host = keys::host_of(key_store.read(cx), &key);
                    key_frame.open(agents::issue_route(&key, host.as_deref()), cx);
                }),
            ),
            (
                Box::new(NoteOnBoard),
                Rc::new(move |_, cx| {
                    note_frame.open_space(page::SPACE, cx);
                    note_view.update(cx, |p, cx| p.open_board_note(cx));
                }),
            ),
        ];
        actions.extend([
            (
                Box::new(NewTask) as Box<dyn gpui::Action>,
                on(|p, cx| p.open_sheet(None, None, cx)),
            ),
            (Box::new(MoveIssue), on(Page::key_move)),
            (Box::new(AssignIssue), on(Page::key_assign)),
            (Box::new(AssignToMe), on(Page::key_assign_me)),
            (Box::new(ChangeEpic), on(Page::key_epic)),
            (Box::new(EditIssue), on(Page::key_edit)),
            (Box::new(LinkIssue), on(Page::key_link)),
            (Box::new(AddSubtask), on(Page::key_subtask)),
            (Box::new(ToggleLayout), on(Page::toggle_view)),
            (Box::new(GroupBy), on(|p, cx| p.group_menu(None, cx))),
            (Box::new(PickSprint), on(Page::open_sprints)),
            (Box::new(MoveToSprint), on(Page::key_move_sprint)),
            (Box::new(SprintField), on(Page::key_sprint_field)),
            (Box::new(UndoSprint), on(Page::undo_sprint)),
            (Box::new(ShowRefused), on(Page::show_refused)),
            (Box::new(OpenInTracker), on(Page::open_in_tracker)),
            (Box::new(ReadAgain), on(Page::read_again)),
            (Box::new(NoteHere), on(Page::key_note)),
            (Box::new(Reply), on(Page::key_reply)),
            (Box::new(CopyBranch), on(Page::copy_branch)),
            (Box::new(UndoAssign), on(Page::undo_assign)),
            // ⌘P with no boards to filter goes on to whatever the app binds to the key (Search files), whichever key a
            // preset gives it.
            (Box::new(FilterBoards), {
                let page = view.clone();
                Rc::new(move |_, cx| {
                    if !page.update(cx, |p, cx| p.filter_boards(cx)) {
                        cx.propagate();
                    }
                })
            }),
        ]);
        let input = |id: &'static str,
                     open: fn(&Page) -> bool,
                     key: fn(&mut Page, &gpui::KeyDownEvent, &mut Context<Page>) -> Typed,
                     caret: bool,
                     cx: &mut App| {
            let (k, l) = (view.clone(), view.clone());
            Input {
                id,
                open: kept_open(&view, open, cx),
                key: Rc::new(move |event, _, cx| k.update(cx, |p, cx| key(p, event, cx))),
                left: Rc::new(move |cx| l.update(cx, |_, cx| cx.notify())),
                selected: Rc::new(|_| None),
                caret: Rc::new(move |_| caret),
            }
        };
        let inputs = vec![
            input(page::NOTE, Page::note_open, Page::note_key, true, cx),
            input(
                page::INPUT_POP,
                |p| p.pop.is_some() || p.issue.link.is_some(),
                Page::pop_or_link_key,
                true,
                cx,
            ),
            input(
                page::INPUT_COMMENT,
                |p| p.issue.comment.is_some(),
                Page::comment_key,
                true,
                cx,
            ),
            input(
                page::INPUT_DESC,
                |p| p.issue.desc.is_some(),
                Page::desc_key,
                true,
                cx,
            ),
            input(page::INPUT_SUB, |_| true, Page::sub_key, false, cx),
            input(page::INPUT_BOARDS, |_| true, Page::boards_key, false, cx),
            input(
                page::INPUT_TITLE,
                |p| p.issue.title.is_some(),
                Page::title_key,
                false,
                cx,
            ),
            accounts_input,
        ];
        // `tasks:` the space; `tasks:connect` its connect card, `tasks:connect-ways` every way in,
        // `tasks:connect-<kind>` that kind's account asked;
        // `tasks:issue=<key>` an issue's page, `tasks:workflow=<key>` its workflow, `tasks:drafts` the Drafts.
        let (snap_frame, snap_view) = (frame.clone(), view.clone());
        let snapshot: artoo_plugin_sdk::shell::Snap = Rc::new(move |arg, cx| {
            snap_frame.go_space(page::SPACE, cx);
            // `tasks:board` the board the store picks, a page of its own, as everything on a board.
            let on_board = arg == "board"
                || arg == "columns"
                || arg == "new"
                || ["sel=", "drop=", "group="]
                    .iter()
                    .any(|p| arg.starts_with(p));
            if on_board {
                snap_view.update(cx, |p, cx| {
                    let id = p
                        .store
                        .read(cx)
                        .board
                        .clone()
                        .or_else(|| side::first_board(p, cx));
                    if let Some(id) = id {
                        p.open_board(&id, cx);
                    }
                });
            }
            // `tasks:issue=<key>&…` that issue's page, then, once read, as the parts after it say: `changed=<who>:<field>+…`
            // (someone else changed those fields, 2 min ago), `conflict=<who>` (the description edited while they
            // changed it, then saved), `shot=<path>` (a comment written with that picture attached, its upload going).
            if let Some(rest) = arg.strip_prefix("issue=") {
                let mut parts = rest.split('&');
                let key = parts.next().unwrap_or_default().to_owned();
                let parts: Vec<String> = parts.map(str::to_owned).collect();
                snap_view.update(cx, |p, cx| p.open_issue(&key, cx));
                if !parts.is_empty() {
                    let view = snap_view.clone();
                    cx.spawn(async move |cx| {
                        let wait = cx.background_executor().clone();
                        wait.timer(std::time::Duration::from_millis(1500)).await;
                        view.update(cx, |p, cx| {
                            for part in &parts {
                                p.snapshot_issue_part(&key, part, cx);
                            }
                        });
                    })
                    .detach();
                }
            }
            // `tasks:workflow=<key>` that issue's workflow over its page, once its moves are read.
            if let Some(key) = arg.strip_prefix("workflow=") {
                let (key, view) = (key.to_owned(), snap_view.clone());
                snap_view.update(cx, |p, cx| p.open_issue(&key, cx));
                cx.spawn(async move |cx| {
                    let wait = cx.background_executor().clone();
                    wait.timer(std::time::Duration::from_millis(1200)).await;
                    view.update(cx, |p, cx| {
                        p.store.update(cx, |s, cx| s.read_moves(&key, cx));
                        p.workflow = Some(key);
                        cx.notify();
                    });
                })
                .detach();
            }
            if arg == "drafts" {
                snap_view.update(cx, |p, cx| p.open_drafts(cx));
            }
            // `tasks:own=columns` the space's own page as columns, `tasks:own=columns+state` grouped by state too.
            if let Some(how) = arg.strip_prefix("own=") {
                snap_view.update(cx, |p, cx| {
                    p.work_columns = how.split('+').any(|w| w == "columns");
                    p.work_by_state = how.split('+').any(|w| w == "state");
                    cx.notify();
                });
            }
            if arg == "boards" {
                snap_view.update(cx, |p, cx| p.open_boards(cx));
            }
            // `tasks:new` New task's sheet over the board.
            if arg == "new" {
                snap_view.update(cx, |p, cx| p.open_sheet(None, None, cx));
            }
            // `tasks:group=epic` the board grouped by epic, `tasks:group=story` by story.
            if let Some(word) = arg.strip_prefix("group=") {
                let group = match word {
                    "epic" => keep::Group::Epic,
                    "story" => keep::Group::Story,
                    _ => keep::Group::State,
                };
                snap_view.update(cx, |p, cx| p.set_group(group, cx));
            }
            // `tasks:columns` the board in columns; `tasks:sel=<key>` that issue picked in the list.
            if arg == "columns" {
                snap_view.update(cx, |p, cx| p.set_board_columns(true, cx));
            }
            if let Some(key) = arg.strip_prefix("sel=") {
                snap_view.update(cx, |p, cx| p.pick_row(key, cx));
            }
            // `tasks:drop=<key>:<column>` that card dropped on that column (0-based) once its moves are read.
            if let Some((key, ix)) = arg.strip_prefix("drop=").and_then(|d| d.split_once(':')) {
                let (key, ix) = (key.to_owned(), ix.parse().unwrap_or(0));
                let view = snap_view.clone();
                snap_view.update(cx, |p, cx| p.set_columns(true, cx));
                cx.spawn(async move |cx| {
                    let wait = cx.background_executor().clone();
                    let wait = move || wait.timer(std::time::Duration::from_millis(1200));
                    wait().await;
                    view.update(cx, |p, cx| {
                        p.store.update(cx, |s, cx| s.read_moves(&key, cx))
                    });
                    wait().await;
                    view.update(cx, |p, cx| p.drop_card(&key, ix, cx));
                })
                .detach();
            }
            // `tasks:board=<host>/<id>&…` that board picked, then, once read, as the parts after it say: `past` (its
            // past sprints read), `slice=<kept slice>` (`sprint:36`, `backlog`, `all`), `mine`, `columns`,
            // `group=epic|story`, `sel=<key>` (that issue picked), `new=<epic>` (New task, in that epic when one is
            // named), `people` (the people beside Mine · All), `pick` (the sprint picker open), `move=<key>` (its Move to open on its row),
            // `select=<key>+<key>` (checked, the bar's Move to open), `moved=<key>+<key>>slice` (moved there, its toast
            // shown), `fresh=<state>` (a state of round 41's `tasks.html?s=`, `Store::force_fresh`). Each step waits
            // 1.5 s for the reads before it: the window is saved later than that only with
            // `ARTOO_SNAPSHOT_MOTION=5000`.
            if let Some(rest) = arg.strip_prefix("board=") {
                let mut parts = rest.split('&');
                let board = parts.next().unwrap_or_default();
                let (host, id) = board
                    .split_once('/')
                    .unwrap_or(("acme.atlassian.net", board));
                let id: crate::model::BoardId = (host.to_owned(), id.to_owned());
                let parts: Vec<String> = parts.map(str::to_owned).collect();
                let view = snap_view.clone();
                snap_view.update(cx, |p, cx| p.open_board(&id, cx));
                cx.spawn(async move |cx| {
                    let wait = cx.background_executor().clone();
                    let wait = move || wait.timer(std::time::Duration::from_millis(1500));
                    wait().await;
                    for part in &parts {
                        if part == "past" {
                            view.update(cx, |p, cx| {
                                p.store.update(cx, |s, cx| {
                                    if let Some(board) = s.board.clone() {
                                        s.read_past(&board, cx);
                                    }
                                })
                            });
                            wait().await;
                        }
                        if let Some(slice) = part.strip_prefix("slice=").and_then(SliceId::parse) {
                            view.update(cx, |p, cx| p.show_slice(slice, cx));
                            wait().await;
                        }
                    }
                    view.update(cx, |p, cx| {
                        for part in &parts {
                            match part.split_once('=').unwrap_or((part, "")) {
                                ("mine", _) => p.set_mine(true, cx),
                                ("columns", _) => p.set_columns(true, cx),
                                ("group", "epic") => p.set_group(crate::keep::Group::Epic, cx),
                                ("group", "story") => p.set_group(crate::keep::Group::Story, cx),
                                ("sel", key) => p.pick_row(key, cx),
                                ("new", epic) => p.open_sheet(
                                    (!epic.is_empty()).then(|| epic.to_owned()),
                                    None,
                                    cx,
                                ),
                                ("people", _) => {
                                    p.open_pop(crate::page::PopKind::People, Anchor::Faces, "", cx)
                                }
                                ("pick", _) => p.open_sprints(cx),
                                ("fresh", state) => p.force_fresh(state, cx),
                                ("move", key) => p.open_move_to(Anchor::Row(key.into()), key, cx),
                                ("select", keys) => {
                                    p.selected = keys.split('+').map(str::to_owned).collect();
                                    p.open_selection_move(cx);
                                }
                                ("moved", m) => {
                                    if let Some((key, to)) = m.split_once('>')
                                        && let Some(to) = SliceId::parse(to)
                                    {
                                        let keys = key.split('+').map(str::to_owned).collect();
                                        p.move_issues(keys, to, false, cx);
                                    }
                                }
                                _ => {}
                            }
                        }
                    });
                })
                .detach();
            }
            if let Some(rest) = arg.strip_prefix("connect") {
                // `connect-jira?site=…&email=…&label=…&token=…&save` fills the form and, with `save` (or `next`), presses its button.
                // Once the space is drawn and the project's accounts are read: a project that reads one counts it before the card opens.
                // `connect+` once the project's own accounts are read: the card from a project that reads one.
                let (rest, fill) = rest.split_once('?').unwrap_or((rest, ""));
                let (again, rest) = match rest.strip_prefix('+') {
                    Some(r) => (true, r),
                    None => (false, rest),
                };
                let (rest, fill, view) = (rest.to_owned(), fill.to_owned(), snap_view.clone());
                cx.spawn(async move |cx| {
                    let wait = cx.background_executor().clone();
                    wait.timer(std::time::Duration::from_millis(1200)).await;
                    for _ in 0..20 {
                        let (drawn, read) = view.read_with(cx, |p, cx| {
                            let sites = p.store.read(cx).sites_in(&p.here);
                            (!p.here.is_empty(), !sites.is_empty())
                        });
                        if drawn && (!again || read) {
                            break;
                        }
                        wait.timer(std::time::Duration::from_millis(200)).await;
                    }
                    view.update(cx, |p, cx| {
                        p.connect(cx);
                        if rest == "-ways" {
                            // As the button does: the card offered by itself steps aside.
                            p.toggle_ways(cx);
                            return;
                        }
                        let project = p.project().to_owned();
                        if let (Some(kind), Some(a)) = (rest.strip_prefix('-'), p.accounts.clone())
                        {
                            a.update(cx, |a, cx| {
                                a.open_in_space(kind, project, cx);
                                a.snapshot_fill(&fill, cx);
                            });
                        }
                    });
                })
                .detach();
            }
        });
        Parts {
            actions,
            inputs,
            overlay: Some(overlay),
            snapshots: vec![("tasks:", snapshot)],
            settings: vec![accounts_rows],
            searches: vec![search::scope(store.clone(), view.clone())],
            pages: Some(Pages {
                space: page::SPACE,
                kinds: &[agents::ISSUE, agents::BOARD, agents::DRAFTS, agents::BOARDS],
                // An issue's page is one down from the board shown last; a board's and the drafts' from the boards.
                parent: |route| match route.kind.as_str() {
                    agents::ISSUE => agents::last_board(),
                    _ => None,
                },
                // A board stays open under the space as a request does, and an issue; the drafts and the boards do not.
                item: |route| {
                    (route.kind != agents::DRAFTS && route.kind != agents::BOARDS)
                        .then(|| route.clone())
                },
                path: Rc::new(move |route: &Route, _, cx: &App| {
                    let s = path_store.read(cx);
                    if route.kind == agents::BOARDS {
                        let n = match s.boards_in(s.here.as_deref().unwrap_or_default()) {
                            Some(store::Read::Done(b)) => Some(b.len().to_string()),
                            _ => None,
                        };
                        return Some(PagePath {
                            lead: None,
                            up: vec![PathUp::new("Tasks", None)],
                            name: "Boards".into(),
                            mono: false,
                            hover: None,
                            count: n,
                            title: None,
                        });
                    }
                    if route.kind == agents::DRAFTS {
                        return Some(PagePath {
                            lead: None,
                            up: vec![PathUp::new("Tasks", None)],
                            name: "Drafts".into(),
                            mono: false,
                            hover: None,
                            count: Some(s.kept.drafts.len().to_string()),
                            title: None,
                        });
                    }
                    if let Some(id) = agents::board_of(route) {
                        return Some(PagePath {
                            lead: None,
                            up: vec![PathUp::new("Tasks", None)],
                            name: s
                                .board_named(&id)
                                .map_or_else(|| "Board".into(), |b| b.name.clone()),
                            mono: false,
                            hover: None,
                            count: None,
                            title: None,
                        });
                    }
                    let key = agents::key_of(route)?;
                    let board = s
                        .picked()
                        .map(|b| PathUp::new(b.name.clone(), Some(agents::board_route(&b.key()))));
                    Some(PagePath {
                        up: std::iter::once(PathUp::new("Tasks", None))
                            .chain(board)
                            .collect(),
                        // Its kind's glyph before its key, as the board's rows have it (Design round 75, A3).
                        lead: s.issue(&key).map(|i| {
                            crate::look::kind_mark(&i.row.kind, i.row.subtask).into_any_element()
                        }),
                        name: key.clone(),
                        mono: false,
                        hover: None,
                        count: None,
                        title: s.issue(&key).map(|i| i.row.summary.clone()),
                    })
                }),
                screen: |route| match route.map(|r| r.kind.as_str()) {
                    Some(agents::ISSUE) => Screen::Own,
                    _ => Screen::List,
                },
                row: Rc::new(move |item: &Route, _: &Route, cx: &App| {
                    let s = row_store.read(cx);
                    if let Some(id) = agents::board_of(item) {
                        let name = s
                            .board_named(&id)
                            .map_or_else(|| "Board".into(), |b| b.name.clone());
                        // `Payments Board`: what it is beside its name (Design round 78, A1).
                        let label = match name.to_lowercase().ends_with("board") {
                            true => name.clone(),
                            false => format!("{name} Board"),
                        };
                        return Some(ItemRow {
                            icon: crate::look::board_glyph_in(14., theme::muted())
                                .into_any_element(),
                            label,
                            mono: false,
                            tip: name,
                            news: false,
                        });
                    }
                    let key = agents::key_of(item)?;
                    let summary = s
                        .issue(&key)
                        .map(|i| i.row.summary.clone())
                        .unwrap_or_default();
                    Some(ItemRow {
                        icon: icons::icon(crate::look::TASKS_ICON)
                            .size(px(14.))
                            .text_color(theme::muted())
                            .into_any_element(),
                        label: format!("{key} {summary}"),
                        mono: false,
                        tip: format!("{key} {summary}"),
                        news: false,
                    })
                }),
                called: |route| match route.map(|r| r.kind.as_str()) {
                    Some(agents::ISSUE) => "this issue",
                    Some(agents::BOARD) => "this board",
                    _ => "these boards",
                },
                link: Rc::new(move |route: Option<&Route>, _, _, cx: &App| {
                    let s = link_store.read(cx);
                    let Some(route) = route else {
                        // The boards: the tracker's own home.
                        let project = s.here.clone().unwrap_or_default();
                        let site = (s.sites_in(&project).into_iter().next())
                            .ok_or("No tracker is connected")?;
                        return Ok(Link {
                            what: crate::trackers::SiteExt::named(&site),
                            url: site.url,
                        });
                    };
                    if let Some(id) = agents::board_of(route) {
                        let site = s.site_of(&id.0).ok_or("No tracker is connected")?;
                        return Ok(Link {
                            url: model::board_url(&site, &id.1),
                            what: s
                                .board_named(&id)
                                .map_or_else(|| id.1.clone(), |b| b.name.clone()),
                        });
                    }
                    let key = agents::key_of(route).ok_or("This page has no link")?;
                    let url = match s.issue(&key) {
                        Some(issue) => issue.url.clone(),
                        None => {
                            let site = (agents::site_of(route).and_then(|host| s.site_of(&host)))
                                .or_else(|| s.sites.first().cloned())
                                .ok_or("No tracker is connected")?;
                            format!("{}/browse/{key}", site.url)
                        }
                    };
                    Ok(Link { url, what: key })
                }),
                view: view.clone().into(),
                // No panel beside: the boards are the space's own page, a board a page of its own (the owner,
                // 2026-12-03).
                side: None,
                show: Rc::new(move |route: Option<&Route>, fresh: bool, cx: &mut App| {
                    shows.update(cx, |p, cx| p.show(route, fresh, cx))
                }),
                keys: Some(ListKeys {
                    step: Rc::new(move |down, cx| {
                        step_view.update(cx, |p, cx| p.list_step(down, cx))
                    }),
                    open: Rc::new(move |cx| open_view.update(cx, |p, cx| p.list_open(cx))),
                }),
                here: Some(Rc::new(move |route: Option<&Route>, cx: &App| {
                    here_of(&here_view, route, cx)
                })),
                bar: Some(Rc::new(move |route: Option<&Route>, cx: &mut App| {
                    bar::bar(&bar_view, route, cx)
                })),
            }),
            ..Default::default()
        }
    });
}

/// ⌘K's Here on the space's pages: an issue's acts on its page, a board's on the board.
fn here_of(page: &Entity<Page>, route: Option<&Route>, cx: &App) -> Vec<&'static str> {
    let p = page.read(cx);
    if p.store.read(cx).sites_in(p.project()).is_empty() {
        return vec!["tasks.new"];
    }
    match route.map(|r| r.kind.as_str()) {
        Some(agents::ISSUE) => vec![
            "tasks.move",
            "tasks.assign",
            "tasks.assign-me",
            "tasks.edit",
            "tasks.subtask",
            "tasks.link",
            "tasks.note",
            "tasks.tracker",
            "tasks.copy-branch",
        ],
        Some(agents::DRAFTS) | None => vec!["tasks.new"],
        Some(_) => vec![
            "tasks.new",
            "tasks.move",
            "tasks.assign",
            "tasks.layout",
            "tasks.group",
            "tasks.board-note",
            "tasks.tracker",
        ],
    }
}

impl Page {
    /// ↑ ↓ on the space's pages that are lists: the boards, a board's rows, or the drafts.
    fn list_step(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.on_boards() {
            self.step_board(down, cx)
        } else if self.drafts {
            self.step_draft(down, cx)
        } else {
            self.step(down, cx)
        }
    }

    /// ↵: the issue picked opened, or the draft as New task.
    fn list_open(&mut self, cx: &mut Context<Self>) {
        self.open_picked(cx)
    }

    fn pop_or_link_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) -> Typed {
        if self.pop.is_none() && self.issue.link.is_some() {
            return self.link_key(event, cx);
        }
        self.pop_key(event, cx)
    }

    /// E: the description edited on an issue's page; on the board, the issue picked opened to edit it.
    fn key_edit(&mut self, cx: &mut Context<Self>) {
        if self.issue_key().is_some() {
            self.edit_description(cx);
        }
    }

    /// L: Link on an issue's page.
    fn key_link(&mut self, cx: &mut Context<Self>) {
        if self.issue_key().is_some() {
            self.open_link(cx);
        }
    }

    /// N: the sub-tasks' empty row on an issue's page; New task on the board.
    fn key_subtask(&mut self, cx: &mut Context<Self>) {
        if self.issue_key().is_some() {
            self.start_sub(cx);
        } else {
            self.open_sheet(None, None, cx);
        }
    }

    /// C: a note for the agent on the paragraph under the pointer (the first), or on the board.
    fn key_note(&mut self, cx: &mut Context<Self>) {
        if self.issue_key().is_some() {
            self.note_on_first_paragraph(cx);
        } else {
            self.open_board_note(cx);
        }
    }

    /// ⌥⌘J: the issue on screen or picked, or the board, in Jira.
    fn open_in_tracker(&mut self, cx: &mut Context<Self>) {
        let s = self.store.read(cx);
        let url = match self.acted_on() {
            Some(key) => s.browse_url(&key),
            None => s
                .picked()
                .and_then(|b| Some(model::board_url(&s.site_of(&b.site)?, &b.id))),
        };
        if let Some(url) = url {
            cx.open_url(&url);
        }
    }

    /// A branch's name for the issue on screen or picked, copied (⌘K, `⋯`).
    fn copy_branch(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.acted_on() else {
            return;
        };
        let summary = self
            .store
            .read(cx)
            .row(&key)
            .map(|r| r.summary.clone())
            .unwrap_or_default();
        cx.write_to_clipboard(ClipboardItem::new_string(page::branch_name(&key, &summary)));
    }
}
