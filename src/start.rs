//! Start with an agent, on an issue's bar (Design round 95, D1): which chat works on it — a new one in a terminal, or
//! one that listens here —, and whether the issue moves to its first state of work with it. The issue goes as a note on
//! it, as every note for an agent does, so the chat reads it with the tracker's own tool.

use crate::model::{Move, State};
use crate::page::{Anchor, Page, Pop, PopKind};
use crate::pop::{Act, Body, Lead, PopRow};
use crate::store::{Read, Store};
use artoo_plugin_sdk::agents::places;
use artoo_plugin_sdk::agents::provider;
use artoo_plugin_sdk::agents::tab::Agents;
use artoo_plugin_sdk::gpui::{App, Context};
use artoo_plugin_sdk::serde_json::json;
use std::rc::Rc;

/// What the chat is asked, on the issue.
const ASK: &str = "Work on this issue: read it, then change the code for what it asks.";

/// The move a start makes: of an issue not begun, the first to a state of work that asks for nothing.
fn begins(state: &State, moves: &[Move]) -> Option<Move> {
    (state.category == "new")
        .then(|| {
            (moves.iter())
                .find(|m| m.to.category == "indeterminate" && m.asks.is_empty())
                .cloned()
        })
        .flatten()
}

fn move_of(s: &Store, key: &str) -> Option<Move> {
    let Some(Read::Done(moves)) = s.moves.get(key) else {
        return None;
    };
    begins(&s.issue(key)?.row.state, moves)
}

impl Page {
    fn agents(&self) -> Option<Rc<dyn Agents>> {
        self.frame.services().get::<Rc<dyn Agents>>()
    }

    /// Whether an issue can be handed to an agent here.
    pub(crate) fn can_start(&self) -> bool {
        self.agents().is_some()
    }

    /// Start with an agent: its menu under the button.
    pub(crate) fn open_start(&mut self, key: &str, cx: &mut Context<Self>) {
        self.start_moves = true;
        let k = key.to_owned();
        self.store.update(cx, |s, cx| s.read_moves(&k, cx));
        self.open_pop(PopKind::Start, Anchor::Bar, key, cx);
    }

    /// The menu's rows: a new chat, those listening, the move.
    pub(crate) fn start_rows(&self, pop: &Pop, cx: &App) -> Body {
        let mut rows = Vec::new();
        if let Some(p) = provider::all(cx).iter().find(|p| p.program().is_some()) {
            let mut row = PopRow::new(Lead::Icon("plus"), "New chat", Act::Start(None));
            row.under = Some(format!("{} · opens a terminal", p.name()));
            rows.push(row);
        }
        if let Some(agents) = self.agents() {
            let on = agents.listening(cx);
            for chat in agents.chats(cx).iter().filter(|c| on.contains(&c.session)) {
                let to = (chat.session.clone(), chat.title.clone());
                let mut row =
                    PopRow::new(Lead::Icon("bot"), chat.title.clone(), Act::Start(Some(to)));
                row.under = Some(format!("{} · listening", chat.agent));
                rows.push(row);
            }
        }
        if let Some(m) = move_of(self.store.read(cx), &pop.key) {
            let mut row = PopRow::new(
                Lead::Check(self.start_moves),
                format!(
                    "Move {} to {}",
                    pop.key,
                    crate::look::display_state(&m.to.name)
                ),
                Act::StartMoves,
            );
            row.rule = !rows.is_empty();
            rows.push(row);
        }
        Body {
            title: String::new(),
            filter: None,
            rows,
            foot: None,
            reading: false,
            link: None,
        }
    }

    /// Issue `key` handed to chat `to`, a new one with none; moved when that is ticked.
    pub(crate) fn start(
        &mut self,
        key: &str,
        to: Option<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        let s = self.store.read(cx);
        let site = s.issue(key).map(|i| i.site.clone()).unwrap_or_default();
        let moves = move_of(s, key).filter(|_| self.start_moves);
        let data = json!({ "key": key, "site": site }).to_string();
        let places = self.frame.places(cx);
        let root = places.root.or_else(|| places.project.clone());
        let (Some(agents), Some(on), Some(root)) =
            (self.agents(), places::on(cx, "jira.issue", &data), root)
        else {
            return self.frame.error("Notes for agents are not here".into(), cx);
        };
        let main = places.project.unwrap_or_else(|| root.clone());
        let (session, title) = to.unwrap_or_default();
        let id = agents.add_comment(places::note(on, ASK.to_owned()), cx);
        if let Some(why) = agents.send_to(vec![id], &session, &title, &root, &main, cx) {
            return self.frame.error(why.into(), cx);
        }
        if let Some(m) = moves {
            self.make_move(key, &m, json!({}), Anchor::Issue, cx);
        }
        self.frame
            .show_tool(Some(artoo_plugin_sdk::agents::view::WINDOW), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_moves_an_issue_not_begun_to_its_first_state_of_work() {
        let state = |category: &str| State {
            category: category.into(),
            ..Default::default()
        };
        let to = |id: &str, category: &str| Move {
            id: id.into(),
            to: state(category),
            ..Default::default()
        };
        let moves = [
            to("1", "done"),
            to("2", "indeterminate"),
            to("3", "indeterminate"),
        ];
        assert_eq!(
            begins(&state("new"), &moves).map(|m| m.id),
            Some("2".into())
        );
        assert!(begins(&state("indeterminate"), &moves).is_none());
        assert!(begins(&state("new"), &moves[..1]).is_none());
    }
}
