//! The connect card, in the space: what a project reading no tracker shows, and what `+` beside Boards opens for
//! another. The accounts kept that the project does not read yet, each with Use; then a row a kind (Jira, Trello, a
//! plugin's) to add an account of, its form opening under it in the same card (`Accounts::space_form`). An account
//! is everyone's; Use and a form saved make this project read it.

use crate::accounts;
use crate::page::Page;
use crate::trackers::{self, SiteExt};
use artoo_plugin_sdk::gpui::{
    self, AnyElement, Context, FontWeight, SharedString, div, prelude::*,
};
use artoo_plugin_sdk::kit::hover::Hover;
use artoo_plugin_sdk::kit::{motion, px, theme};

/// The column's width, its words and its two groups (Design round 81, A1 and A2).
const WIDTH: f32 = 520.;

/// The mark set as a form opens or closes in the card.
const MOVING: &str = "connect-form";

/// What a kind asks for an account, in words: `A site, an email and an API token`, `An API key and a token`.
fn asks(kind: &artoo_tasks_api::TrackerKind) -> String {
    if kind.id == trackers::JIRA {
        return "A site and a token; on Cloud, an email too".into();
    }
    let a = |word: &str| match word.chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    };
    let own = kind.hosts.iter().any(|h| !h.starts_with('*'));
    let words = match (kind.user.as_ref().map(|(user, _)| user), own) {
        (Some(user), true) => format!("{} {user} and a token", capital(a(user))),
        (Some(user), false) => format!("A site, {} {user} and a token", a(user)),
        (None, true) => "A token".into(),
        (None, false) => "A site and a token".into(),
    };
    // A kind another plugin offers says whose it is (The Design's 145: `from the YouTrack plugin`).
    match kind.id.as_str() {
        trackers::TRELLO => words,
        _ => format!("{words} · from the {} plugin", kind.name),
    }
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// A row of a group: a mark, its name and what it is, and its button; a hairline over it after the first.
fn row(
    id: SharedString,
    mark: AnyElement,
    name: String,
    about: String,
    end: Option<AnyElement>,
    first: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .py(px(9.))
        .when(!first, |d| d.border_t_1().border_color(theme::border()))
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme::text())
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::muted())
                        .truncate()
                        .child(about),
                ),
        )
        .children(end)
}

/// A group of the column, framed, its name heading it: `Your accounts`, `Add an account` (Design round 81, A2).
fn group(text: &str) -> gpui::Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(theme::border())
        // A shade over the page, as Design's cards (`--background-03`).
        .bg(theme::card())
        .overflow_hidden()
        .child(
            div()
                .px(px(14.))
                .pt(px(10.))
                .pb(px(4.))
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(text.to_owned()),
        )
}

impl Page {
    /// The connect card for project `project`; `more` when it reads a tracker already, so the board is a step back.
    pub(crate) fn connect_page(
        &mut self,
        project: &str,
        more: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let accounts = self.accounts.clone();
        let form = (accounts.as_ref()).and_then(|a| a.update(cx, |a, cx| a.space_form(cx)));
        let opened = (accounts.as_ref()).and_then(|a| a.read(cx).space_kind());
        // A form opened or closed: what goes folds out and what comes folds in, moving together (#110).
        if self.connect_open != opened {
            self.connect_open = opened.clone();
            self.motion.mark(MOVING);
            motion::redraw_after(cx);
        }
        let moving = self.motion.recent(MOVING);
        let fold = |p: &Self, key: String, open: bool, content: AnyElement| {
            motion::folding(&p.folds, &p.heights, moving, key, open, content)
        };
        // While an account is being added, the card is its form alone, so Connect stays in sight.
        let kept = self.store.read(cx).sites_not_in(project);
        // A Trello account says whom it is, its user name read once (The Design's 146).
        let trello: Vec<_> = (kept.iter()).filter(|s| s.trello()).cloned().collect();
        if !trello.is_empty() {
            self.store.update(cx, |s, cx| s.read_who(&trello, cx));
        }
        let mut card = div().w_full().flex().flex_col().gap(px(16.));
        if !kept.is_empty() {
            let mut yours = group("Your accounts");
            for (n, site) in kept.into_iter().enumerate() {
                let host = site.key().to_owned();
                let kind = trackers::kind(&site.kind);
                // Jira Cloud's user is an email, said; Trello's (its API key) is not, its user name is.
                let me = self.store.read(cx).me.get(&host).cloned();
                let about = match (&site.user, site.cloud(), me) {
                    (Some(user), true, _) => format!("{user} · Jira Cloud"),
                    (_, _, Some(me)) if site.trello() => format!("{} · @{}", site.tracker(), me.id),
                    _ => site.tracker(),
                };
                let (store, project) = (self.store.clone(), project.to_owned());
                let link = host.clone();
                let us = cx.entity().downgrade();
                let end = crate::look::small_button(format!("tasks-use-{host}"), "Use")
                    .h(px(28.))
                    .tip("Read its boards in this project")
                    .on_click(move |_, _, cx| {
                        let linked = store.update(cx, |s, cx| s.link(&project, &link, true, cx));
                        us.update(cx, |p, cx| {
                            if let Err(why) = linked {
                                p.frame.error(why.into(), cx);
                            }
                            p.connected(cx);
                        })
                        .ok();
                    })
                    .into_any_element();
                yours = yours.child(row(
                    format!("tasks-account-{host}").into(),
                    accounts::mark(&kind).into_any_element(),
                    site.named(),
                    about,
                    Some(end),
                    n == 0,
                ));
            }
            // Kept in sight while a form is open: the accounts there already stay a click away (Design round 81, B2).
            card = card.child(yours);
        }
        let mut adds = group("Add an account");
        let mut form = form;
        // Jira first, as the most asked for; the others as they claim hosts.
        let mut kinds = trackers::kinds();
        kinds.sort_by_key(|k| k.id != trackers::JIRA);
        for (n, kind) in kinds.into_iter().enumerate() {
            let open = opened.as_deref() == Some(kind.id.as_str());
            let about = (accounts.as_ref())
                .filter(|_| open)
                .and_then(|a| a.read(cx).space_about())
                .unwrap_or_else(|| asks(&kind));
            let end = (!open).then(|| {
                let (accounts, id, project) =
                    (accounts.clone(), kind.id.clone(), project.to_owned());
                crate::look::small_button(format!("tasks-add-{}", kind.id), "Add…")
                    .h(px(28.))
                    .on_click(move |_, _, cx| {
                        if let Some(a) = &accounts {
                            a.update(cx, |a, cx| a.open_in_space(&id, project.clone(), cx));
                        }
                    })
                    .into_any_element()
            });
            let line = row(
                format!("tasks-kind-{}", kind.id).into(),
                accounts::mark(&kind).into_any_element(),
                kind.name.clone(),
                about,
                end,
                n == 0 || opened.is_some(),
            )
            // The kind whose form is open a shade lighter over it (Design round 81, B2).
            .when(open, |d| d.bg(theme::dialog()))
            .into_any_element();
            // Another kind folds away while one's form is open.
            let shown = opened.is_none() || open;
            adds = adds.children(fold(self, format!("connect-kind-{}", kind.id), shown, line));
            if open && let Some(form) = form.take() {
                adds = adds.children(fold(self, format!("connect-form-{}", kind.id), true, form));
            }
        }
        card = card.child(adds);
        // Under the card, in its middle (Design round 81, C1), words on an outlined button.
        let back = more.then(|| {
            div().pt(px(10.)).flex().justify_center().child(
                crate::look::small_button("tasks-connect-back", "Back to the boards")
                    .h(px(28.))
                    .on_click(cx.listener(|p, _, _, cx| p.connected(cx))),
            )
        });
        (self.page_frame_own())
            .child(
                div()
                    .id("tasks-connect")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .px(px(24.))
                    // Its title 104 from the window's top, as Design's card (145).
                    .pt(px(68.))
                    .pb(px(40.))
                    // A column of its own, its words left as a page's (Design round 81, A2).
                    .child(
                        div()
                            .w(px(WIDTH))
                            .max_w_full()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child("Connect a tracker"),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(theme::muted())
                                    .child(
                                        "Its boards and issues show here, beside the code and the merge \
                                         requests that touch them. An account is kept once, for every \
                                         project.",
                                    ),
                            )
                            .child(div().pt(px(14.)).child(card))
                            .children(back),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_says_what_an_account_asks() {
        assert_eq!(
            asks(&trackers::jira()),
            "A site and a token; on Cloud, an email too"
        );
        assert_eq!(asks(&trackers::trello()), "An API key and a token");
    }
}
