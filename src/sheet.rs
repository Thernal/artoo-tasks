//! New task: a sheet over the window — the project, its kind, the epic (from the group it was opened in), the state
//! (from the column it was opened in), the summary and the description, who does it, its priority, labels and sprint,
//! then what the project's create screen asks for beside them. Create ⌘↵; Save as draft ⌘S keeps it on this Mac; esc lets it go. The drafts: the side
//! panel's Drafts, a list beside a preview, a draft opening as the sheet again.

use crate::keep::Draft;
use crate::look;
use crate::model::{self, Caps, Column, Field, Kind, Move, Person, State, Write};
use crate::page::{Anchor, Page, PopKind, compose};
use crate::pop::{Act, Lead, PopRow};
use crate::store::{Read, Store, now};
use crate::trackers::SiteExt;
use crate::wiki;
use artoo_plugin_sdk::core::textedit::TextEdit;
use artoo_plugin_sdk::gpui::{
    self, AnyElement, ClickEvent, Context, FontWeight, KeyDownEvent, SharedString, div, prelude::*,
};
use artoo_plugin_sdk::kit::composer::{Compose, ComposeAct, Look, Target, Typed as Written};
use artoo_plugin_sdk::kit::hover::Hover;
use artoo_plugin_sdk::kit::{components, controls, icons, input, px, theme};
use artoo_plugin_sdk::serde_json::{Value, json};
use std::rc::Rc;

/// Which of the sheet's text has the keyboard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum At {
    Summary,
    Description,
}

/// What a task sent without a title is refused for.
const NEEDS_TITLE: &str = "A task needs a title";

/// The sheet's description composer (`Page::compose_tool`).
const DESCRIPTION: crate::page::ComposeOf = |p| p.sheet.as_mut().map(|s| &mut s.description);

/// The fields the sheet draws itself; the create screen's others follow under "… asks for".
const OWN: [&str; 12] = [
    "project",
    "issuetype",
    "summary",
    "description",
    "assignee",
    "priority",
    "labels",
    "reporter",
    "parent",
    "customfield_10020",
    "sprint",
    "customfield_10014",
];

/// The board's column New task was opened from: the task is made in the workflow's first state, then moved into
/// the column's.
#[derive(Clone, Debug, PartialEq)]
pub struct InColumn {
    pub column: Column,
    /// The state the column is drawn with: its mark on the sheet.
    pub state: State,
    /// Every state of the board, its other columns' too.
    pub board: Vec<String>,
}

/// A task made from a column, its page opening: once it is read there, moved into the column's state when it is not
/// in one already.
pub struct Arriving {
    pub key: String,
    pub column: Column,
}

/// New task being written.
pub struct Sheet {
    pub host: String,
    /// The project's key and name.
    pub project: (String, String),
    pub kind: Option<Kind>,
    /// The epic's key, when the board has epics.
    pub epic: Option<String>,
    /// The issue it is a sub-task of, and its summary.
    pub parent: Option<(String, String)>,
    pub column: Option<InColumn>,
    pub summary: String,
    pub summary_edit: TextEdit,
    pub description: Compose,
    pub at: At,
    /// The other fields set, by id: the value as the create screen takes it, and its words.
    pub values: Vec<(String, Value, String)>,
    /// The draft it was opened from.
    pub draft: Option<u64>,
    /// Why the tracker refused it.
    pub refused: Option<String>,
    pub creating: bool,
    /// The kind whose create screen's defaults were filled in, once each.
    pub defaulted: Option<String>,
    /// The files picked with the clip, attached once it is made (The Design's 127: Attach a file).
    pub files: Vec<std::path::PathBuf>,
}

impl Sheet {
    fn value(&self, id: &str) -> Option<&(String, Value, String)> {
        self.values.iter().find(|(f, _, _)| f == id)
    }

    fn set(&mut self, id: &str, value: Value, words: String) {
        self.values.retain(|(f, _, _)| f != id);
        if !value.is_null() {
            self.values.push((id.to_owned(), value, words));
        }
    }

    /// A value added to or taken from a field of many.
    fn toggle(&mut self, id: &str, value: Value, words: &str) {
        let (mut list, mut names) = match self.value(id) {
            Some((_, Value::Array(l), w)) => (
                l.clone(),
                w.split(", ")
                    .filter(|x| !x.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        match list.iter().position(|v| *v == value) {
            Some(ix) => {
                list.remove(ix);
                names.retain(|n| n != words);
            }
            None => {
                list.push(value);
                names.push(words.to_owned());
            }
        }
        if list.is_empty() {
            self.set(id, Value::Null, String::new());
        } else {
            self.set(id, Value::Array(list), names.join(", "));
        }
    }
}

/// The create screen's fields beyond the sheet's own, required ones first, then components and fix versions.
fn asked(screen: &[Field]) -> Vec<Field> {
    let mut out: Vec<Field> = (screen.iter())
        .filter(|f| f.required && !OWN.contains(&f.id.as_str()))
        .cloned()
        .collect();
    for want in ["components", "fixVersions", "duedate"] {
        if let Some(f) = screen.iter().find(|f| f.id == want && !f.required) {
            out.push(f.clone());
        }
    }
    out
}

/// The move from where issue `now` is into `column`'s state, the column's first state it reaches first: none when it
/// is in one already, why when the workflow has none.
fn move_into(now: &State, column: &Column, moves: &[Move]) -> Result<Option<Move>, String> {
    if column.states.contains(&now.id) {
        return Ok(None);
    }
    (column.states.iter())
        .find_map(|id| moves.iter().find(|m| &m.to.id == id))
        .cloned()
        .map(Some)
        .ok_or_else(|| {
            format!(
                "{} has no move to {}",
                look::display_state(&now.name),
                look::display_state(&column.name)
            )
        })
}

impl Page {
    /// New task, from the board picked: its project, the kind `Task` (a sub-task's under `parent`), in `epic`.
    pub fn open_sheet(
        &mut self,
        epic: Option<String>,
        parent: Option<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        self.open_sheet_from(epic, parent, None, cx)
    }

    /// New task from the board's column named `column` (its `+`), drawn with `state`: made, then moved there.
    pub fn open_sheet_in(&mut self, column: &str, state: State, cx: &mut Context<Self>) {
        let info = self
            .store
            .read(cx)
            .board_info()
            .cloned()
            .unwrap_or_default();
        let board = (info.columns.iter())
            .flat_map(|c| c.states.iter().cloned())
            .collect();
        let column = (info.columns.iter())
            .find(|c| c.name == column)
            .cloned()
            .map(|column| InColumn {
                column,
                state,
                board,
            });
        self.open_sheet_from(None, None, column, cx)
    }

    fn open_sheet_from(
        &mut self,
        epic: Option<String>,
        parent: Option<(String, String)>,
        column: Option<InColumn>,
        cx: &mut Context<Self>,
    ) {
        let s = self.store.read(cx);
        let parent_issue = parent
            .as_ref()
            .and_then(|(k, _)| s.issue(k).map(|i| (i.site.clone(), i.row.project.clone())));
        let board = s.picked().cloned();
        let host = (parent_issue.as_ref().map(|(h, _)| h.clone()))
            .or_else(|| board.as_ref().map(|b| b.site.clone()))
            .or_else(|| s.sites.first().map(|x| x.key().to_owned()))
            .unwrap_or_default();
        let project = (parent_issue.map(|(_, p)| p))
            .or_else(|| board.as_ref().and_then(|b| b.project.clone()))
            .unwrap_or_default();
        let me = s.me.get(&host).cloned();
        let cloud = s.site_of(&host).is_some_and(|x| x.cloud());
        let sprint = s.board_info().and_then(|i| i.active().cloned());
        let name = match s.projects.get(&host) {
            Some(Read::Done(list)) => list
                .iter()
                .find(|(k, _)| *k == project)
                .map(|(_, n)| n.clone()),
            _ => None,
        };
        let name = name
            .or_else(|| board.as_ref().map(|b| b.name.clone()))
            .unwrap_or_else(|| project.clone());
        let mut sheet = Sheet {
            host: host.clone(),
            project: (project.clone(), name),
            kind: None,
            epic: if parent.is_some() { None } else { epic },
            parent: parent.clone(),
            column,
            summary: parent.as_ref().map(|(_, s)| s.clone()).unwrap_or_default(),
            summary_edit: TextEdit::new(
                parent.as_ref().map(|(_, s)| s.clone()).unwrap_or_default(),
            ),
            description: compose(Target::Request(0), ""),
            at: At::Summary,
            values: Vec::new(),
            draft: None,
            refused: None,
            creating: false,
            defaulted: None,
            files: Vec::new(),
        };
        // No one has it until picked, its chip saying Assignee, as The Design's New task (127, 154).
        let _ = (me, cloud);
        if let (Some(sp), None) = (sprint, &parent) {
            sheet.set("sprint", json!(sp.id), sp.name.clone());
        }
        self.sheet = Some(sheet);
        self.sheet_kinds(cx);
        self.sheet_shown.set(true);
        cx.notify();
    }

    /// The project's kinds read, the kind picked when none is (`Task`, a sub-task's kind under a parent), its create
    /// screen read.
    fn sheet_kinds(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let (host, project) = (sheet.host.clone(), sheet.project.0.clone());
        self.store
            .update(cx, |s, cx| s.read_kinds(&host, &project, cx));
        let kinds = match self
            .store
            .read(cx)
            .kinds
            .get(&(host.clone(), project.clone()))
        {
            Some(Read::Done(k)) => k.clone(),
            _ => Vec::new(),
        };
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        if sheet.kind.is_none() {
            let sub = sheet.parent.is_some();
            sheet.kind = (kinds
                .iter()
                .find(|k| k.subtask == sub && k.name == "Task")
                .cloned())
            .or_else(|| kinds.iter().find(|k| k.subtask == sub).cloned());
        }
        if let Some(kind) = sheet.kind.clone() {
            self.store.update(cx, |s, cx| {
                s.read_create_screen(&host, &project, &kind.id, cx)
            });
        }
        self.sheet_defaults(cx);
    }

    /// A read arrived: the kind picked once the project's kinds are read, the screen's defaults once it is; a task
    /// made from a column moved once its page has it.
    pub fn sheet_heard(&mut self, cx: &mut Context<Self>) {
        self.arrival(cx);
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let key = (sheet.host.clone(), sheet.project.0.clone());
        if sheet.kind.is_none() {
            if matches!(self.store.read(cx).kinds.get(&key), Some(Read::Done(_))) {
                self.sheet_kinds(cx);
            }
        } else {
            self.sheet_defaults(cx);
        }
    }

    /// A task made from a column, its page on screen and read there: moved into the column's state as Move to moves
    /// it (a move that asks, asking on its page), or why the workflow has no such move said under its state.
    fn arrival(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self.arriving.as_ref() else {
            return;
        };
        let key = a.key.clone();
        if self.issue_key().as_deref() != Some(key.as_str()) {
            return;
        }
        let s = self.store.read(cx);
        let Some(now) = s.issue(&key).map(|i| i.row.state.clone()) else {
            return;
        };
        let picked = if a.column.states.contains(&now.id) {
            Ok(None)
        } else {
            match s.moves.get(&key) {
                Some(Read::Done(moves)) => move_into(&now, &a.column, moves),
                Some(Read::Failed(why)) => Err(why.clone()),
                Some(Read::Reading) => return,
                None => {
                    self.store.update(cx, |s, cx| s.read_moves(&key, cx));
                    return;
                }
            }
        };
        let Some(a) = self.arriving.take() else {
            return;
        };
        match picked {
            Ok(None) => {}
            Ok(Some(m)) if m.asks.is_empty() => {
                self.make_move(&key, &m, json!({}), Anchor::Issue, cx)
            }
            Ok(Some(m)) => {
                self.open_pop(PopKind::Ask, Anchor::Issue, &key, cx);
                if let Some(p) = self.pop.as_mut() {
                    p.asked = vec![0; m.asks.len()];
                    p.ask = Some(m);
                }
            }
            Err(why) => {
                self.refused_to = Some(look::display_state(&a.column.name));
                self.refusal = Some((Anchor::Issue, key.clone()));
                self.store.update(cx, |s, cx| {
                    s.refused.insert((key, "state".into()), why);
                    cx.notify();
                });
            }
        }
    }

    /// The create screen's defaults filled in where nothing is set, once for each kind; not the priority, whose chip
    /// says Priority until picked as The Design's New task (127), the tracker giving its own when none is sent.
    fn sheet_defaults(&mut self, cx: &mut Context<Self>) {
        let screen = self.sheet_screen(cx);
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        let Some(kind) = sheet.kind.as_ref().map(|k| k.id.clone()) else {
            return;
        };
        if screen.is_empty() || sheet.defaulted.as_ref() == Some(&kind) {
            return;
        }
        sheet.defaulted = Some(kind);
        for f in &screen {
            if sheet.value(&f.id).is_some() || f.many() || f.id == "priority" {
                continue;
            }
            // A field whose values are the board's states (Trello's list) starts in the column's.
            let landing = (sheet.column.as_ref()).and_then(|c| column_value(f, c));
            if let Some((id, name)) = landing.or_else(|| f.default.clone()) {
                sheet.set(&f.id, json!({ "id": id }), name);
            }
        }
    }

    /// The create screen of the sheet's kind, when read.
    fn sheet_screen(&self, cx: &Context<Self>) -> Vec<Field> {
        let Some(sheet) = self.sheet.as_ref() else {
            return Vec::new();
        };
        let Some(kind) = &sheet.kind else {
            return Vec::new();
        };
        match self.store.read(cx).create_screens.get(&(
            sheet.host.clone(),
            sheet.project.0.clone(),
            kind.id.clone(),
        )) {
            Some(Read::Done(f)) => f.clone(),
            _ => Vec::new(),
        }
    }

    pub fn close_sheet(&mut self, cx: &mut Context<Self>) {
        self.sheet = None;
        self.sheet_shown.set(false);
        if self
            .pop
            .as_ref()
            .is_some_and(|p| matches!(p.anchor, Anchor::Sheet(_)))
        {
            self.close_pop(cx);
        }
        cx.notify();
    }

    /// A key while the sheet is open: its popover's first, then ⌘↵ ⌘S esc ⇥, then the text with the keyboard.
    pub fn sheet_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.pop.is_some() {
            self.pop_key(event, cx);
            return;
        }
        let writing = self.sheet.as_ref().is_some_and(|s| s.at == At::Description);
        if writing && self.compose_emoji(DESCRIPTION, event, cx) {
            return;
        }
        let key = &event.keystroke;
        let m = &key.modifiers;
        match key.key.as_str() {
            "enter" if m.platform => return self.create(cx),
            "s" if m.platform => return self.keep_draft(cx),
            "escape" => return self.close_sheet(cx),
            "tab" => {
                if let Some(s) = self.sheet.as_mut() {
                    s.at = if s.at == At::Summary {
                        At::Description
                    } else {
                        At::Summary
                    };
                }
                return cx.notify();
            }
            _ => {}
        }
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        match sheet.at {
            At::Summary => {
                if let input::Edit::Enter { .. } =
                    input::edit(&mut sheet.summary, &mut sheet.summary_edit, key, cx)
                {
                    sheet.at = At::Description;
                }
            }
            At::Description => {
                if self.compose_short(DESCRIPTION, key, cx) {
                    return;
                }
                let Some(sheet) = self.sheet.as_mut() else {
                    return;
                };
                if let Written::Cancel = sheet.description.edit_key(key, cx) {
                    self.close_sheet(cx);
                    return;
                }
            }
        }
        cx.notify();
    }

    /// The rows of the sheet's popover for field `id`.
    pub fn sheet_rows(
        &self,
        id: &str,
        filter: &str,
        cx: &Context<Self>,
    ) -> (String, Vec<PopRow>, bool) {
        let Some(sheet) = self.sheet.as_ref() else {
            return (String::new(), Vec::new(), false);
        };
        let s = self.store.read(cx);
        let fits = |t: &str| filter.is_empty() || t.to_lowercase().contains(filter);
        let row = |lead: Lead, text: String, value: Value, words: String| PopRow {
            lead,
            text,
            sub: None,
            hint: None,
            hint_glyph: None,
            more: None,
            key: None,
            checked: false,
            rule: false,
            head: None,
            under: None,
            facts: Vec::new(),
            yours: None,
            tip: None,
            act: Act::Sheet(id.to_owned(), value, words),
        };
        let current = sheet
            .value(id)
            .map(|(_, v, _)| v.clone())
            .unwrap_or(Value::Null);
        match id {
            "project" => {
                let (list, reading) = done_or_reading(s.projects.get(&sheet.host));
                let rows = (list.into_iter())
                    .filter(|(k, n)| fits(k) || fits(n))
                    .map(|(k, n)| {
                        let mut r = row(Lead::None, n.clone(), json!(k), n);
                        r.hint = Some(k.clone());
                        r.checked = k == sheet.project.0;
                        r
                    })
                    .collect();
                ("Project".into(), rows, reading)
            }
            "issuetype" => {
                let (list, reading) =
                    done_or_reading(s.kinds.get(&(sheet.host.clone(), sheet.project.0.clone())));
                let sub = sheet.parent.is_some();
                let rows = (list.into_iter())
                    .filter(|k| k.subtask == sub && fits(&k.name))
                    .map(|k| {
                        let mut r = row(
                            Lead::Kind(k.name.clone()),
                            k.name.clone(),
                            json!(k.id),
                            k.name.clone(),
                        );
                        r.checked = sheet.kind.as_ref().is_some_and(|x| x.id == k.id);
                        r
                    })
                    .collect();
                ("Type".into(), rows, reading)
            }
            "epic" => {
                let info = s.board_info().cloned().unwrap_or_default();
                let mut rows: Vec<PopRow> = (info.epics.iter())
                    .filter(|e| fits(&e.name) || fits(&e.key))
                    .map(|e| {
                        let mut r = row(
                            Lead::Epic(e.clone()),
                            e.name.clone(),
                            json!(e.key),
                            e.name.clone(),
                        );
                        r.hint = Some(e.key.clone());
                        r.checked = sheet.epic.as_deref() == Some(&e.key);
                        r
                    })
                    .collect();
                let mut none = row(Lead::Ring, "No epic".into(), Value::Null, String::new());
                none.rule = !rows.is_empty();
                none.checked = sheet.epic.is_none();
                rows.push(none);
                ("Epic".into(), rows, false)
            }
            "assignee" => {
                let cloud = s.site_of(&sheet.host).is_some_and(|x| x.cloud());
                let me = s.me.get(&sheet.host).cloned();
                let mut people: Vec<Person> = Vec::new();
                for r in s.board_rows().cloned().unwrap_or_default() {
                    if let Some(p) = r.assignee
                        && !people.contains(&p)
                        && me.as_ref() != Some(&p)
                    {
                        people.push(p);
                    }
                }
                people.sort_by(|a, b| a.name.cmp(&b.name));
                let mut rows = Vec::new();
                if let Some(me) = me.filter(|_| fits("you") || filter.is_empty()) {
                    let mut r = row(
                        Lead::Face("You".into(), true),
                        "You".into(),
                        person_value(&me, cloud),
                        "You".into(),
                    );
                    r.checked = current == person_value(&me, cloud);
                    rows.push(r);
                }
                if fits("unassigned") {
                    let mut r = row(Lead::NoOne, "Unassigned".into(), Value::Null, String::new());
                    r.checked = current.is_null();
                    rows.push(r);
                }
                for p in people.into_iter().filter(|p| fits(&p.name)) {
                    let mut r = row(
                        Lead::Face(p.name.clone(), false),
                        p.name.clone(),
                        person_value(&p, cloud),
                        p.name.clone(),
                    );
                    r.checked = current == person_value(&p, cloud);
                    rows.push(r);
                }
                ("Assignee".into(), rows, false)
            }
            "sprint" => {
                let info = s.board_info().cloned().unwrap_or_default();
                let mut rows: Vec<PopRow> = (info.sprints.iter())
                    .filter(|x| x.state != "closed" && fits(&x.name))
                    .map(|x| {
                        let mut r = row(Lead::None, x.name.clone(), json!(x.id), x.name.clone());
                        r.checked = current.as_u64() == Some(x.id);
                        r
                    })
                    .collect();
                let mut back = row(Lead::None, "Backlog".into(), Value::Null, String::new());
                back.rule = !rows.is_empty();
                back.checked = current.is_null();
                rows.push(back);
                ("Sprint".into(), rows, false)
            }
            "labels" => {
                let mut labels: Vec<(String, usize)> = Vec::new();
                for r in s.board_rows().cloned().unwrap_or_default() {
                    for l in r.labels {
                        match labels.iter_mut().find(|(x, _)| *x == l) {
                            Some((_, n)) => *n += 1,
                            None => labels.push((l, 1)),
                        }
                    }
                }
                labels.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                let on = |l: &str| {
                    current
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(l)))
                };
                let mut rows: Vec<PopRow> = (labels.into_iter())
                    .filter(|(l, _)| fits(l))
                    .map(|(l, n)| {
                        let mut r = row(Lead::Check(on(&l)), l.clone(), json!(l), l.clone());
                        r.act = Act::SheetMany(id.to_owned(), json!(l), l.clone());
                        r.hint = Some(n.to_string());
                        r
                    })
                    .collect();
                let typed = filter.trim();
                if !typed.is_empty() && !rows.iter().any(|r| r.text.to_lowercase() == typed) {
                    let mut r = row(
                        Lead::Icon("plus"),
                        format!("Create “{typed}”"),
                        json!(typed),
                        typed.to_owned(),
                    );
                    r.act = Act::SheetMany(id.to_owned(), json!(typed), typed.to_owned());
                    rows.insert(0, r);
                }
                ("Labels".into(), rows, false)
            }
            _ => {
                let screen = self.sheet_screen(cx);
                let Some(field) = screen.iter().find(|f| f.id == id).cloned() else {
                    return (id.to_owned(), Vec::new(), true);
                };
                let has = |name: &str| match &current {
                    Value::Array(l) => l.iter().any(|v| {
                        v["name"].as_str() == Some(name) || v["value"].as_str() == Some(name)
                    }),
                    v => v["name"].as_str() == Some(name) || v["value"].as_str() == Some(name),
                };
                let mut rows: Vec<PopRow> = (field.values.iter())
                    .filter(|(_, n)| fits(n))
                    .map(|(vid, n)| {
                        let value = if vid.is_empty() {
                            json!({ "name": n })
                        } else {
                            json!({ "id": vid, "name": n })
                        };
                        let lead = if field.many() {
                            Lead::Check(has(n))
                        } else {
                            Lead::None
                        };
                        let mut r = row(lead, n.clone(), value.clone(), n.clone());
                        if field.many() {
                            r.act = Act::SheetMany(id.to_owned(), value, n.clone());
                        }
                        r.checked = !field.many() && has(n);
                        if id == "priority" {
                            r.sub = Some(look::priority_of(n).0.to_owned());
                        }
                        r
                    })
                    .collect();
                // A field of words or a number: what is typed is its value.
                let typed = filter.trim();
                if field.values.is_empty() && !typed.is_empty() {
                    let value = match field.kind.as_str() {
                        "number" => typed
                            .parse::<f64>()
                            .map(|n| json!(n))
                            .unwrap_or(json!(typed)),
                        _ => json!(typed),
                    };
                    rows.push(row(
                        Lead::Icon("pencil"),
                        format!("Set to “{typed}”"),
                        value,
                        typed.to_owned(),
                    ));
                }
                (field.name.clone(), rows, false)
            }
        }
    }

    /// A row of the sheet's popover picked: the field set (a field of many toggled).
    pub fn sheet_pick(&mut self, act: Act, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        match act {
            Act::Sheet(id, value, words) => {
                match id.as_str() {
                    "project" => {
                        let key = value.as_str().unwrap_or_default().to_owned();
                        if key != sheet.project.0 {
                            sheet.project = (key, words);
                            sheet.kind = None;
                            sheet.values.retain(|(f, _, _)| {
                                ["assignee", "labels", "sprint"].contains(&f.as_str())
                            });
                            sheet.epic = None;
                        }
                    }
                    "issuetype" => {
                        sheet.kind = Some(Kind {
                            id: value.as_str().unwrap_or_default().to_owned(),
                            name: words,
                            subtask: sheet.parent.is_some(),
                        });
                    }
                    "epic" => sheet.epic = value.as_str().map(str::to_owned),
                    _ => sheet.set(&id, value, words),
                }
                self.close_pop(cx);
                self.sheet_kinds(cx);
            }
            Act::SheetMany(id, value, words) => {
                sheet.toggle(&id, value, &words);
                if let Some(p) = self.pop.as_mut() {
                    p.filter.clear();
                    p.edit = TextEdit::new(String::new());
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn open_sheet_pop(&mut self, field: &str, cx: &mut Context<Self>) {
        self.open_pop(
            PopKind::Sheet(field.to_owned()),
            Anchor::Sheet(field.to_owned()),
            "",
            cx,
        );
    }

    /// The fields the tracker takes for the sheet as it stands, and the epic and sprint sent after it is made.
    fn sheet_fields(&self, cx: &Context<Self>) -> Result<Value, String> {
        let sheet = self.sheet.as_ref().ok_or("No task")?;
        let summary = sheet.summary.trim();
        if summary.is_empty() {
            return Err(NEEDS_TITLE.into());
        }
        let kind = sheet.kind.as_ref().ok_or("Pick a type")?;
        let screen = self.sheet_screen(cx);
        for f in asked(&screen) {
            if f.required && sheet.value(&f.id).is_none() {
                return Err(format!("{} asks for {}", sheet.project.1, f.name));
            }
        }
        let mut fields = json!({
            "project": { "key": sheet.project.0 },
            "issuetype": { "id": kind.id },
            "summary": summary,
        });
        let text = sheet.description.edit.text().trim();
        if !text.is_empty() {
            fields["description"] = json!(wiki::from_markdown(text));
        }
        if let Some((parent, _)) = &sheet.parent {
            fields["parent"] = json!({ "key": parent });
        }
        for (id, value, _) in &sheet.values {
            if id != "sprint" {
                fields[id.as_str()] = value.clone();
            }
        }
        Ok(fields)
    }

    /// ⌘↵: made on the tracker; its page opened, put in its epic and sprint after.
    pub fn create(&mut self, cx: &mut Context<Self>) {
        let fields = match self.sheet_fields(cx) {
            Ok(f) => f,
            Err(why) => {
                if let Some(s) = self.sheet.as_mut() {
                    s.refused = Some(why);
                }
                return cx.notify();
            }
        };
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        if sheet.creating {
            return;
        }
        sheet.creating = true;
        sheet.refused = None;
        let Some(site) = self.store.read(cx).site_of(&sheet.host) else {
            return;
        };
        let (epic, sprint, draft, column, files) = (
            sheet.epic.clone(),
            sheet.value("sprint").and_then(|(_, v, _)| v.as_u64()),
            sheet.draft,
            sheet.column.clone(),
            sheet.files.clone(),
        );
        let made = cx.background_spawn(async move {
            let made = model::write(&site, &Write::created(fields))?;
            let key = made["key"]
                .as_str()
                .ok_or("The tracker gave no key")?
                .to_owned();
            // Its epic and sprint: their own calls, as a board moves an issue into them.
            let mut after = Vec::new();
            if let Some(epic) = &epic
                && let Err(why) = model::write(&site, &Write::in_epic(&key, Some(epic)))
            {
                after.push(format!("Not put in {epic}: {why}"));
            }
            if let Some(sprint) = sprint
                && let Err(why) = model::write(&site, &Write::in_sprint(&key, Some(sprint)))
            {
                after.push(format!("Not put in the sprint: {why}"));
            }
            // The files picked with the clip, each its own call as an issue's + Add makes it.
            for file in &files {
                if let Err(why) = model::attach(&site, &key, file) {
                    let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
                    after.push(format!("{} not attached: {why}", name.unwrap_or_default()));
                }
            }
            Ok::<_, String>((key, after))
        });
        cx.spawn(async move |this, cx| {
            let made = made.await;
            this.update(cx, |p, cx| match made {
                Ok((key, after)) => {
                    if let Some(id) = draft {
                        p.store.update(cx, |s, _| {
                            s.kept.drafts.retain(|d| d.id != id);
                            s.kept.write();
                        });
                    }
                    p.close_sheet(cx);
                    p.store
                        .update(cx, |s, cx| s.read_board(crate::store::Ask::Written, cx));
                    for why in after {
                        p.frame.error(why.into(), cx);
                    }
                    // Into the column's state once its page has it: a tracker makes it in the workflow's first.
                    p.arriving = column.map(|c| Arriving {
                        key: key.clone(),
                        column: c.column,
                    });
                    p.open_issue(&key, cx);
                }
                Err(why) => {
                    if let Some(s) = p.sheet.as_mut() {
                        s.creating = false;
                        s.refused = Some(why);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// The clip: files picked, attached to the task once it is made.
    fn pick_sheet_files(&mut self, cx: &mut Context<Self>) {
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
            this.update(cx, |p, cx| {
                if let Some(s) = p.sheet.as_mut() {
                    for path in paths.into_iter().filter(|p| p.is_file()) {
                        if !s.files.contains(&path) {
                            s.files.push(path);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// ⌘S: kept on this Mac as a draft, the sheet closed.
    pub fn keep_draft(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let mut words: Vec<String> = Vec::new();
        let (mut fields, mut said) = (json!({}), json!({}));
        for (id, value, w) in &sheet.values {
            fields[id.as_str()] = value.clone();
            if !w.is_empty() {
                words.push(w.clone());
                said[id.as_str()] = json!(w);
            }
        }
        if let Some(epic) = &sheet.epic {
            fields["epic"] = json!(epic);
        }
        if let Some((parent, _)) = &sheet.parent {
            fields["parent"] = json!(parent);
        }
        if let Some(c) = &sheet.column {
            fields["state"] = json!({
                "column": c.column.name, "states": c.column.states, "board": c.board,
                "id": c.state.id, "name": c.state.name, "category": c.state.category,
            });
            said["state"] = json!(look::display_state(&c.column.name));
        }
        let s = self.store.read(cx);
        let draft = Draft {
            id: sheet.draft.unwrap_or_else(|| s.kept.next_id()),
            site: sheet.host.clone(),
            project: format!("{} {}", sheet.project.0, sheet.project.1),
            kind: sheet
                .kind
                .as_ref()
                .map(|k| (k.id.clone(), k.name.clone()))
                .unwrap_or_default(),
            summary: sheet.summary.trim().to_owned(),
            description: sheet.description.edit.text().to_owned(),
            fields,
            words: words.join(" · "),
            said,
            at: now(),
            // Kept by you now, an agent's too once you saved it.
            by: String::new(),
        };
        let id = draft.id;
        self.store.update(cx, |s, cx| {
            s.kept.drafts.retain(|d| d.id != id);
            s.kept.drafts.insert(0, draft);
            s.kept.write();
            cx.notify();
        });
        self.draft_pick = Some(id);
        self.close_sheet(cx);
    }

    /// Draft `id` opened as the sheet again.
    pub fn open_draft(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(d) = self
            .store
            .read(cx)
            .kept
            .drafts
            .iter()
            .find(|d| d.id == id)
            .cloned()
        else {
            return;
        };
        let (project, name) = d
            .project
            .split_once(' ')
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .unwrap_or((d.project.clone(), d.project.clone()));
        let mut values = Vec::new();
        let words: Vec<&str> = d.words.split(" · ").collect();
        let mut w = words.iter();
        let (mut epic, mut parent, mut column) = (None, None, None);
        if let Some(o) = d.fields.as_object() {
            for (k, v) in o {
                match k.as_str() {
                    "epic" => epic = v.as_str().map(str::to_owned),
                    "parent" => parent = v.as_str().map(|p| (p.to_owned(), String::new())),
                    "state" => column = in_column(v),
                    _ => values.push((
                        k.clone(),
                        v.clone(),
                        (d.said[k.as_str()].as_str().map(str::to_owned))
                            .or_else(|| crate::issue::value_words(v))
                            .or_else(|| w.next().map(|x| (*x).to_owned()))
                            .unwrap_or_default(),
                    )),
                }
            }
        }
        self.sheet = Some(Sheet {
            host: d.site.clone(),
            project: (project, name),
            kind: (!d.kind.0.is_empty()).then(|| Kind {
                id: d.kind.0.clone(),
                name: d.kind.1.clone(),
                subtask: parent.is_some(),
            }),
            epic,
            parent,
            column,
            summary: d.summary.clone(),
            summary_edit: TextEdit::new(d.summary.clone()),
            description: compose(Target::Request(0), &d.description),
            at: At::Summary,
            values,
            draft: Some(d.id),
            refused: None,
            creating: false,
            // A draft keeps what it was left with: no default fills a field emptied on purpose.
            defaulted: (!d.kind.0.is_empty()).then(|| d.kind.0.clone()),
            files: Vec::new(),
        });
        self.sheet_kinds(cx);
        self.sheet_shown.set(true);
        cx.notify();
    }

    fn delete_draft(&mut self, id: u64, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            s.kept.drafts.retain(|d| d.id != id);
            s.kept.write();
            cx.notify();
        });
        if self.draft_pick == Some(id) {
            self.draft_pick = None;
        }
        cx.notify();
    }

    /// A chip of New task's row (Design round 78, C1: Linear's new issue): `lead`, then `words`, or `empty` (the
    /// field's name) while it has none, a click opening its menu; `wanted`, one the project requires and has not got,
    /// in amber with its dot.
    fn sheet_chip(
        &mut self,
        field: &str,
        lead: AnyElement,
        words: Option<String>,
        empty: &str,
        wanted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let anchor = Anchor::Sheet(field.into());
        let open = self.pop_at(&anchor, PopKind::Sheet(field.into()));
        let picked = field.to_owned();
        let set = words.is_some();
        // The head's crumbs are The Design's `.nt-h .pill`, 24 high, the type's with its ▾.
        let crumb = matches!(field, "project" | "issuetype");
        div()
            .relative()
            .flex_none()
            .child(
                div()
                    .id(SharedString::from(format!("sheet-{field}")))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    // The Design's `.nt-props .pill`: 28 high; one the project needs ringed in its `--warning`
                    // at 45 %, a 5 px dot of it after the name (127).
                    .h(px(if crumb { 24. } else { 28. }))
                    .px(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if open {
                        theme::focus().into()
                    } else if wanted {
                        look::tint(theme::needs_you(), 0.45)
                    } else {
                        theme::border().into()
                    })
                    .text_size(px(12.))
                    .text_color(if set { theme::text() } else { theme::body() })
                    // A pill's faint fill on the dialog (The Design's 127), as the kit's pills have it.
                    .bg(theme::overlay(3))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover()))
                    .child(lead)
                    .child(
                        div()
                            .max_w(px(200.))
                            .truncate()
                            .child(words.unwrap_or_else(|| empty.to_owned())),
                    )
                    .when(wanted, |d| {
                        d.child(div().size(px(5.)).rounded_full().bg(theme::needs_you()))
                    })
                    .when(field == "issuetype", |d| {
                        d.child(
                            icons::icon("chevron")
                                .size(px(12.))
                                .text_color(theme::muted()),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.open_sheet_pop(&picked, cx)
                    })),
            )
            .children(self.pop_here(&anchor, PopKind::Sheet(field.into()), cx))
            .into_any_element()
    }

    /// The sheet over the window (the part's `Overlay`).
    pub fn sheet_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(sheet) = self.sheet.as_ref() else {
            return div().into_any_element();
        };
        let s = self.store.read(cx);
        let has_epics =
            sheet.parent.is_none() && s.board_info().is_some_and(|i| !i.epics.is_empty());
        let epic = sheet.epic.as_ref().and_then(|k| {
            s.board_info()
                .and_then(|i| i.epics.iter().find(|e| &e.key == k).cloned())
        });
        let host = sheet.host.clone();
        let me_name = s.me.get(&host).map(|m| m.name.clone());
        // What the tracker has: a Trello board is its project, its short link no key to read; its labels are set on
        // Trello.
        let caps = s.site_of(&host).map(|x| x.caps()).unwrap_or(Caps::ALL);
        let project = sheet.project.clone();
        let kind = sheet.kind.clone();
        let parent = sheet.parent.clone();
        let column = sheet.column.clone();
        let at = sheet.at;
        let summary = sheet.summary.clone();
        // A title missing is said under the title, until one is typed (Design round 95, E5); the rest at the foot.
        let untitled = sheet.refused.as_deref() == Some(NEEDS_TITLE);
        let refused = sheet.refused.clone().filter(|_| !untitled);
        let untitled = untitled && sheet.summary.trim().is_empty();
        let creating = sheet.creating;
        let files: Vec<String> = (sheet.files.iter())
            .map(|f| {
                f.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        let words_of = |id: &str| {
            sheet
                .value(id)
                .map(|(_, _, w)| w.clone())
                .filter(|w| !w.is_empty())
        };
        let (assignee, priority, labels, sprint) = (
            words_of("assignee"),
            words_of("priority"),
            words_of("labels"),
            words_of("sprint"),
        );
        let screen = self.sheet_screen(cx);
        let asks = asked(&screen);
        let asks_words: Vec<(Field, Option<String>)> = asks
            .into_iter()
            .map(|f| {
                let w = self
                    .sheet
                    .as_ref()
                    .and_then(|s| s.value(&f.id).map(|(_, _, w)| w.clone()));
                (f, w)
            })
            .collect();
        let has_priority = screen.is_empty() || screen.iter().any(|f| f.id == "priority");
        let typing_summary = at == At::Summary;
        let edit = &self
            .sheet
            .as_ref()
            .map(|s| s.summary_edit.clone())
            .unwrap_or_else(|| TextEdit::new(String::new()));
        let summary_field = input::field(
            &summary,
            typing_summary,
            if parent.is_some() {
                "Sub-task title"
            } else {
                "Task title"
            },
            &input::Look::default(),
            || {
                input::text_body(
                    &summary,
                    edit,
                    input::Look::default(),
                    Default::default(),
                    None,
                )
                .into_any_element()
            },
        );
        // The title as Linear's new issue has it: large, no box round it (Design round 78, C1).
        let summary_box = div()
            .id("sheet-summary")
            .w_full()
            .min_h(px(30.))
            .flex()
            .items_center()
            .text_size(px(18.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_text()
            .child(summary_field)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some(s) = this.sheet.as_mut() {
                    s.at = At::Summary;
                }
                cx.notify();
            }));
        let page = cx.entity();
        let acts: artoo_plugin_sdk::kit::composer::ComposeActs = Rc::new(move |act, cx| {
            page.update(cx, |this, cx| {
                // A press outside the emoji picker may be on another field, which then has the keyboard.
                if !matches!(act, ComposeAct::CloseEmoji)
                    && let Some(s) = this.sheet.as_mut()
                {
                    s.at = At::Description;
                }
                if this.compose_tool(DESCRIPTION, &act, cx) {
                    return;
                }
                if let (
                    Some(s),
                    ComposeAct::Place {
                        at,
                        shift,
                        clicks,
                        drag,
                        lower,
                    },
                ) = (this.sheet.as_mut(), act)
                {
                    s.description.place(at, shift, clicks, drag, lower);
                }
                cx.notify();
            });
        });
        // The outline is the accent only while it has the keyboard, as the summary's is.
        let look = Look {
            tone: if at == At::Description {
                theme::accent()
            } else {
                theme::floating()
            },
            placeholder: "Add a description…".into(),
            head: None,
            lead: None,
            // Its tools while it is written in; a sheet just opened is its words alone (Design 127).
            tools: if at == At::Description {
                crate::page::tools()
            } else {
                Vec::new()
            },
            tail: Vec::new(),
            folded: false,
            focused: at == At::Description,
            lines: None,
            completion: None,
            measure: div().into_any_element(),
            link_base: None,
            clip: false,
            preview: true,
        };
        // On the sheet's own colour, no box of its own while it has not the keyboard (Design round 78, C1).
        // Its words under the title's first letter, as The Design's `.nt-desc` (127): the input's own inset taken back.
        let description = self.sheet.as_ref().map(|s| {
            s.description
                .render_input(look, acts, cx)
                .ml(px(-14.))
                .mt(px(-12.))
                .bg(theme::floating())
                // No box, written in or not (the owner, 2026-12-26).
                .border_color(theme::floating())
        });
        // The head: the project and the kind as crumbs, each its menu, then what is being made (Design round 78, C1).
        let letters: String = (if caps.project_keys {
            project.0.clone()
        } else {
            project.1.clone()
        })
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase();
        let project_mark = div()
            .flex_none()
            .size(px(16.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::hover())
            .text_size(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::muted())
            .child(letters)
            .into_any_element();
        let project_chip = self.sheet_chip(
            "project",
            project_mark,
            Some(project.1.clone()),
            "Project",
            false,
            cx,
        );
        let kind_chip = self.sheet_chip(
            "issuetype",
            kind.as_ref().map_or_else(
                || div().into_any_element(),
                |k| look::kind_mark(&k.name, k.subtask).into_any_element(),
            ),
            kind.as_ref().map(|k| k.name.clone()),
            "Type",
            false,
            cx,
        );
        let chevron = || {
            icons::icon("chevron-right")
                .size(px(12.))
                .text_color(theme::faint())
        };
        let mut head = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(48.))
            .px(px(16.))
            .text_size(px(13.))
            .child(project_chip)
            .child(chevron());
        if let Some((pk, _)) = &parent {
            head = head
                .child(self.issue_link("sheet-parent", pk, look::key(pk), cx))
                .child(chevron());
        }
        head = head
            .child(kind_chip)
            .child(div().text_color(theme::faint()).child(if parent.is_some() {
                "New sub-task"
            } else {
                "New task"
            }))
            .child(div().flex_1())
            .child(
                div()
                    .id("sheet-x")
                    .cursor_pointer()
                    .child(icons::icon("x").size(px(14.)).text_color(theme::muted()))
                    .tip("Cancel")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_sheet(cx))),
            );
        // Its properties a row of chips, each its menu: a chip says its value, or the field's name while it has none.
        let mut chips = div().flex().flex_wrap().items_center().gap(px(6.));
        // The state it lands in, unless a field of the screen says it (Trello's List, started in the column's); from
        // no column, where the board's first column starts it (Design round 78, C1: `To do` first among the chips).
        let from_column = column.is_some();
        let landing = match column.filter(|c| !screen.iter().any(|f| column_value(f, c).is_some()))
        {
            Some(c) => Some((
                look::display_state(&c.column.name),
                c.state.clone(),
                format!(
                    "Made, then moved to {}",
                    look::display_state(&c.column.name)
                ),
                "From its column on the board",
            )),
            // A board whose columns are not read yet starts it in its first state of all, To do.
            None if !from_column => {
                let s = self.store.read(cx);
                let rows = s.board_rows().cloned().unwrap_or_default();
                let (name, state) = match s.board_info().filter(|i| !i.columns.is_empty()) {
                    Some(info) => (
                        look::display_state(&info.columns[0].name),
                        crate::board::column_state(info, rows.iter(), 0),
                    ),
                    None => (
                        look::display_state("To Do"),
                        State {
                            name: "To Do".into(),
                            category: "new".into(),
                            ..Default::default()
                        },
                    ),
                };
                Some((
                    name,
                    state,
                    "Where the board starts a new issue".to_owned(),
                    "Its first state",
                ))
            }
            None => None,
        };
        if let Some((name, state, said, title)) = landing {
            chips = chips.child(
                div()
                    .id("sheet-state")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme::border())
                    .text_size(px(12.))
                    .text_color(theme::text())
                    .child(look::state_mark(&state, 12.))
                    .child(name.clone())
                    .tip_two(title, said),
            );
        }
        if has_priority {
            let lead = match &priority {
                Some(p) => look::priority(p, false).into_any_element(),
                // None yet: the bars at Medium, as The Design's New task draws Priority (127).
                None => look::priority("Medium", false).into_any_element(),
            };
            chips = chips.child(self.sheet_chip("priority", lead, priority, "Priority", false, cx));
        }
        // "You" is drawn with your own initial.
        let who_lead = match &assignee {
            Some(w) => {
                let mine = w == "You";
                let name = (mine.then(|| me_name.clone()).flatten()).unwrap_or_else(|| w.clone());
                look::face(&name, mine, 14.).into_any_element()
            }
            None => icons::icon("user")
                .size(px(12.))
                .text_color(theme::muted())
                .into_any_element(),
        };
        chips = chips.child(self.sheet_chip("assignee", who_lead, assignee, "Assignee", false, cx));
        if s_has_sprints(&self.store, cx) {
            let lead = icons::icon("flag")
                .size(px(12.))
                .text_color(theme::muted())
                .into_any_element();
            chips = chips.child(self.sheet_chip("sprint", lead, sprint, "Sprint", false, cx));
        }
        if has_epics {
            let lead = match &epic {
                Some(e) => div()
                    .flex_none()
                    .size(px(6.))
                    .rounded_full()
                    .bg(look::epic_color(e))
                    .into_any_element(),
                None => icons::icon("circle")
                    .size(px(12.))
                    .text_color(theme::muted())
                    .into_any_element(),
            };
            let words = epic.as_ref().map(|e| e.name.clone());
            chips = chips.child(self.sheet_chip("epic", lead, words, "Epic", false, cx));
        }
        if caps.labels {
            let lead = icons::icon("tag")
                .size(px(12.))
                .text_color(theme::muted())
                .into_any_element();
            chips = chips.child(self.sheet_chip("labels", lead, labels, "Labels", false, cx));
        }
        // What the project asks for besides, a chip each; one it requires and has not got in amber.
        let asks_row = (!asks_words.is_empty()).then(|| {
            let mut row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .child(
                    div()
                        .text_color(theme::muted())
                        .child(format!("{} asks for", project.1)),
                );
            for (f, w) in &asks_words {
                let wanted = f.required && w.as_ref().is_none_or(|w| w.is_empty());
                let words = w.clone().filter(|w| !w.is_empty());
                row = row.child(self.sheet_chip(
                    &f.id,
                    div().into_any_element(),
                    words.map(|w| format!("{} {w}", f.name)),
                    &f.name,
                    wanted,
                    cx,
                ));
            }
            row
        });
        let form = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .px(px(16.))
            .pb(px(12.))
            .child(summary_box)
            .children(untitled.then(|| look::mistake(NEEDS_TITLE).pb(px(4.))))
            .child(div().min_h(px(96.)).children(description))
            .child(div().pt(px(4.)).child(chips))
            .children(asks_row);
        div()
            .id("tasks-sheet-scrim")
            .absolute()
            .size_full()
            // Nothing under it takes a press while the sheet is open.
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            // 120 from the window's top over the theme's scrim, as Design's sheet (round 78, C1).
            .pt(px(115.))
            .bg(theme::scrim())
            .child(
                div()
                    .id("tasks-sheet")
                    .occlude()
                    .w(px(720.))
                    .max_w(gpui::relative(0.92))
                    .max_h(px(640.))
                    .flex()
                    .flex_col()
                    .rounded(px(12.))
                    // What floats over the page (`--background-04`), as Design's sheet.
                    .bg(theme::floating())
                    .border_1()
                    .border_color(theme::island_border())
                    .shadow_lg()
                    .child(head)
                    .child(
                        div()
                            .id("tasks-sheet-form")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(form),
                    )
                    .children(refused.map(|why| {
                        div()
                            .mx(px(16.))
                            .mb(px(8.))
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(6.))
                            .bg(look::tint(theme::removed(), 0.12))
                            .text_size(px(12.))
                            .text_color(theme::removed())
                            .child(why)
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(52.))
                            .px(px(12.))
                            .border_t_1()
                            .border_color(theme::border())
                            // The clip first, its files after it (The Design's 127 `nt-f`: Attach a file).
                            .child(
                                components::icon_button(
                                    "sheet-attach",
                                    "paperclip",
                                    components::Size::Bar,
                                )
                                .tip("Attach a file")
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| this.pick_sheet_files(cx),
                                )),
                            )
                            .children(files.iter().enumerate().map(|(ix, name)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .h(px(24.))
                                    .pl(px(8.))
                                    .pr(px(2.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(theme::border())
                                    .bg(theme::overlay(3))
                                    .text_size(px(12.))
                                    .text_color(theme::body())
                                    .child(div().max_w(px(160.)).truncate().child(name.clone()))
                                    .child(
                                        components::icon_button(
                                            SharedString::from(format!("sheet-file-{ix}")),
                                            "x",
                                            components::Size::Inner,
                                        )
                                        .tip("Not this one")
                                        .on_click(
                                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                if let Some(s) = this.sheet.as_mut()
                                                    && ix < s.files.len()
                                                {
                                                    s.files.remove(ix);
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    )
                            }))
                            // Every action of a popover at its right end, one height (the owner, 2026-11-26).
                            .child(div().flex_1())
                            .child(
                                look::button("sheet-draft", "Save as draft")
                                    .tip("Keep it on this Mac")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.keep_draft(cx)
                                    })),
                            )
                            .child(
                                controls::primary_button(
                                    "sheet-create",
                                    if creating {
                                        "Creating…"
                                    } else if parent.is_some() {
                                        "Create sub-task"
                                    } else {
                                        "Create task"
                                    },
                                    "⌘↵",
                                )
                                .on_click(
                                    cx.listener(|this, _: &ClickEvent, _, cx| this.create(cx)),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// Drafts: kept on this Mac until created, a list beside the one picked.
    pub fn drafts_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // Whose a draft is, and when it was kept: `Your agent · 2m`; yours, when alone.
        let by_when = |d: &Draft| {
            let when = look::short_ago(d.at);
            match d.by.is_empty() {
                true => when,
                false => format!("{} · {when}", d.by),
            }
        };
        let drafts = self.store.read(cx).kept.drafts.clone();
        if drafts.is_empty() {
            return artoo_plugin_sdk::kit::island()
                .flex_1()
                .flex()
                .flex_col()
                .bg(theme::editor())
                .child(controls::empty_state(
                    "pencil",
                    "No drafts".into(),
                    "New task's Save as draft keeps one here, and so does your agent".into(),
                    None,
                ))
                .into_any_element();
        }
        let pick = self
            .draft_pick
            .filter(|id| drafts.iter().any(|d| d.id == *id))
            .unwrap_or(drafts[0].id);
        // A draft a line (Design round 78, C2): its glyph, its summary, where it goes and its type quiet after it,
        // when at the end; the one picked lit with the accent's rail.
        let mut list = div()
            .id("tasks-drafts")
            .size_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(8.))
            .overflow_y_scroll();
        for d in &drafts {
            let id = d.id;
            let on = id == pick;
            list = list.child(
                div()
                    .id(SharedString::from(format!("draft-{id}")))
                    .relative()
                    .flex_none()
                    .h(px(40.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(artoo_plugin_sdk::kit::ROW_RADIUS))
                    // The accent's edge bending with the row's corners, as a comment's (the owner, 2026-12-21).
                    .when(on, |x| {
                        x.bg(theme::selected()).child(controls::edge(
                            theme::accent(),
                            2.,
                            artoo_plugin_sdk::kit::ROW_RADIUS,
                        ))
                    })
                    .when(!on, |x| x.hover(|x| x.bg(theme::hover())))
                    .cursor_pointer()
                    .child(
                        icons::icon("pencil")
                            .flex_none()
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .text_color(theme::text())
                            .child(if d.summary.is_empty() {
                                "No summary".to_owned()
                            } else {
                                d.summary.clone()
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .child(format!("{} · {}", project_name(&d.project), d.kind.1)),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(theme::faint())
                            .child(by_when(d)),
                    )
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        this.draft_pick = Some(id);
                        if e.click_count() > 1 {
                            this.open_draft(id, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let d = drafts
            .iter()
            .find(|d| d.id == pick)
            .cloned()
            .unwrap_or_default();
        // The preview's facts, labelled rows with a rule under each (Design's facts).
        let kv = |k: &str, v: AnyElement| {
            div()
                .flex()
                .items_center()
                .min_h(px(36.))
                .border_b_1()
                .border_color(theme::border())
                .text_size(px(13.))
                .child(
                    div()
                        .w(px(100.))
                        .flex_none()
                        .text_color(theme::faint())
                        .child(k.to_owned()),
                )
                .child(v)
        };
        let id = d.id;
        let mut rows = div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(theme::border())
            .child(kv(
                "Where",
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(theme::text())
                    // The project's letters on its mark, then its name (Design round 78, C2).
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(artoo_plugin_sdk::kit::monogram::monogram(
                                &artoo_plugin_sdk::kit::monogram::initials(project_name(
                                    &d.project,
                                )),
                                artoo_plugin_sdk::kit::monogram::hue(&d.project),
                                18.,
                            ))
                            .child(project_name(&d.project).to_owned()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(look::kind_mark(&d.kind.1, false))
                            .child(d.kind.1.clone()),
                    )
                    .into_any_element(),
            ));
        if let Some(o) = d.fields.as_object() {
            for (k, v) in o {
                let said = d.said[k.as_str()].as_str().map(str::to_owned);
                if let Some(w) = said.or_else(|| crate::issue::value_words(v)) {
                    rows = rows.child(kv(
                        &field_name(k),
                        div().text_color(theme::text()).child(w).into_any_element(),
                    ));
                }
            }
        }
        // Its head: Draft and when it was kept; the bin, Edit and Create task at the end (Design round 78, C2).
        let head = div()
            .flex_none()
            .h(px(44.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(theme::border())
            .child(
                div()
                    .id("draft-kept")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(theme::muted())
                    .child(
                        icons::icon("pencil")
                            .size(px(14.))
                            .text_color(theme::muted()),
                    )
                    .child(format!("Draft · {}", look::short_ago(d.at)))
                    .tip_two(
                        "Draft",
                        format!(
                            "Kept on this Mac until it is created · saved {}",
                            artoo_plugin_sdk::kit::format::ago(d.at)
                        ),
                    ),
            )
            .child(div().flex_1())
            .child(
                components::button(
                    "draft-delete",
                    components::Kind::Quiet,
                    components::Size::Bar,
                )
                .w(px(components::Size::Bar.height()))
                .px(px(0.))
                .child(
                    icons::icon("trash")
                        .size(px(14.))
                        .text_color(theme::removed()),
                )
                .tip("Delete the draft  ⌘⌫")
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.delete_draft(id, cx)),
                ),
            )
            .child(
                look::button("draft-edit", "Edit")
                    .tip("Edit in New task  ↵")
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.open_draft(id, cx)),
                    ),
            )
            .child(
                components::button_with(
                    "draft-create",
                    components::Kind::Primary,
                    components::Size::Bar,
                    None,
                    "Create task",
                )
                // Created at once; what the board still asks for keeps New task open on it.
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_draft(id, cx);
                    this.create(cx);
                })),
            );
        let preview = artoo_plugin_sdk::kit::island()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::editor())
            .child(head)
            .child(
                div()
                    .id("draft-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .px(px(24.))
                    .py(px(20.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child(d.summary.clone()),
                    )
                    .child(rows)
                    .when(!d.description.is_empty(), |x| {
                        x.child(div().text_size(px(13.)).text_color(theme::text()).child(
                            artoo_plugin_sdk::kit::markdown::body(
                                &d.description,
                                true,
                                "tasks-draft-desc",
                                None,
                                None,
                                cx,
                            ),
                        ))
                    }),
            );
        let list = artoo_plugin_sdk::kit::island()
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme::editor())
            .child(list);
        self.frame
            .list_page(list.into_any_element(), preview.into_any_element(), cx)
    }

    /// ↑ ↓ through the drafts.
    pub fn step_draft(&mut self, down: bool, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self
            .store
            .read(cx)
            .kept
            .drafts
            .iter()
            .map(|d| d.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let at = self
            .draft_pick
            .and_then(|id| ids.iter().position(|x| *x == id))
            .unwrap_or(0);
        let next = if down {
            (at + 1).min(ids.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.draft_pick = Some(ids[next]);
        cx.notify();
    }
}

fn s_has_sprints(store: &gpui::Entity<Store>, cx: &Context<Page>) -> bool {
    store
        .read(cx)
        .board_info()
        .is_some_and(|i| !i.sprints.is_empty())
}

/// A person as the create screen takes them: by account id on Cloud, by user name on Server.
fn person_value(p: &Person, cloud: bool) -> Value {
    if cloud {
        json!({ "accountId": p.id })
    } else {
        json!({ "name": p.id })
    }
}

fn done_or_reading<T: Clone>(read: Option<&Read<Vec<T>>>) -> (Vec<T>, bool) {
    match read {
        Some(Read::Done(v)) => (v.clone(), false),
        Some(Read::Reading) | None => (Vec::new(), true),
        Some(Read::Failed(_)) => (Vec::new(), false),
    }
}

/// A field's id as its row says it.
/// A draft's column, as `keep_draft` writes it.
fn in_column(v: &Value) -> Option<InColumn> {
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let ids = |k: &str| -> Vec<String> {
        (v[k].as_array().into_iter().flatten())
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect()
    };
    v["states"].as_array()?;
    Some(InColumn {
        column: Column {
            name: text("column"),
            states: ids("states"),
        },
        state: State {
            id: text("id"),
            name: text("name"),
            category: text("category"),
        },
        board: ids("board"),
    })
}

/// When field `f`'s values are the board's states (Trello's `List`, which a card is made in), its value that is one
/// of the column's, the column's first first.
fn column_value(f: &Field, c: &InColumn) -> Option<(String, String)> {
    if f.values.is_empty() || !f.values.iter().all(|(id, _)| c.board.contains(id)) {
        return None;
    }
    (c.column.states.iter()).find_map(|s| f.values.iter().find(|(id, _)| id == s).cloned())
}

/// A draft's project by its name, its key left out (`PAY Payments` → `Payments`); a key alone stays.
fn project_name(project: &str) -> &str {
    project
        .split_once(' ')
        .map_or(project, |(_, name)| name.trim())
}

fn field_name(id: &str) -> String {
    match id {
        "assignee" => "Assignee".into(),
        "priority" => "Priority".into(),
        "labels" => "Labels".into(),
        "sprint" => "Sprint".into(),
        "components" => "Component".into(),
        "fixVersions" => "Fix version".into(),
        "duedate" => "Due".into(),
        "epic" => "Epic".into(),
        "parent" => "Parent".into(),
        "state" => "State".into(),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_asks_what_the_screen_requires_then_components() {
        let f = |id: &str, required: bool| Field {
            id: id.into(),
            name: id.into(),
            required,
            ..Default::default()
        };
        let screen = vec![
            f("summary", true),
            f("fixVersions", false),
            f("customfield_1", true),
            f("components", false),
            f("issuetype", true),
        ];
        let ids: Vec<String> = asked(&screen).into_iter().map(|f| f.id).collect();
        assert_eq!(ids, ["customfield_1", "components", "fixVersions"]);
    }

    #[test]
    fn a_task_from_a_column_moves_into_its_first_state_it_reaches() {
        let st = |id: &str, name: &str| State {
            id: id.into(),
            name: name.into(),
            category: "indeterminate".into(),
        };
        let to = |id: &str, name: &str| Move {
            id: format!("go-{id}"),
            name: name.into(),
            to: st(id, name),
            asks: Vec::new(),
        };
        let column = Column {
            name: "In progress".into(),
            states: vec!["3".into(), "4".into()],
        };
        let todo = st("1", "To Do");
        let moves = [to("9", "Done"), to("4", "Blocked"), to("3", "In Progress")];
        assert_eq!(
            move_into(&todo, &column, &moves),
            Ok(Some(moves[2].clone()))
        );
        assert_eq!(move_into(&st("4", "Blocked"), &column, &moves), Ok(None));
        assert_eq!(
            move_into(&todo, &column, &moves[..1]),
            Err("To do has no move to In progress".to_owned())
        );
        // Trello's List starts in the column's list; a field whose ids only look like states (a priority's) does not.
        let c = InColumn {
            column,
            state: st("3", "In Progress"),
            board: vec!["1".into(), "3".into(), "4".into(), "9".into()],
        };
        let field = |values: &[(&str, &str)]| Field {
            values: (values.iter())
                .map(|(id, name)| (id.to_string(), name.to_string()))
                .collect(),
            ..Default::default()
        };
        let list = field(&[("1", "Next up"), ("4", "Doing")]);
        assert_eq!(column_value(&list, &c), Some(("4".into(), "Doing".into())));
        let priority = field(&[("1", "Highest"), ("2", "High"), ("3", "Medium")]);
        assert_eq!(column_value(&priority, &c), None);
    }

    #[test]
    fn a_drafts_column_reads_back_as_kept() {
        let kept = json!({
            "column": "In review", "states": ["10001"], "board": ["10000", "10001"],
            "id": "10001", "name": "In Review", "category": "indeterminate",
        });
        let back = in_column(&kept).unwrap();
        assert_eq!(back.column.name, "In review");
        assert_eq!(back.column.states, ["10001"]);
        assert_eq!(back.state.name, "In Review");
        assert_eq!(back.board, ["10000", "10001"]);
        assert!(in_column(&json!("10001")).is_none());
    }

    #[test]
    fn a_field_of_many_toggles_its_values() {
        let mut s = Sheet {
            host: String::new(),
            project: Default::default(),
            kind: None,
            epic: None,
            parent: None,
            column: None,
            summary: String::new(),
            summary_edit: TextEdit::new(String::new()),
            description: compose(Target::Request(0), ""),
            at: At::Summary,
            values: Vec::new(),
            draft: None,
            refused: None,
            creating: false,
            defaulted: None,
            files: Vec::new(),
        };
        s.toggle("labels", json!("ledger"), "ledger");
        s.toggle("labels", json!("refunds"), "refunds");
        assert_eq!(s.value("labels").unwrap().2, "ledger, refunds");
        s.toggle("labels", json!("ledger"), "ledger");
        assert_eq!(s.value("labels").unwrap().1, json!(["refunds"]));
        s.toggle("labels", json!("refunds"), "refunds");
        assert!(s.value("labels").is_none());
    }
}
