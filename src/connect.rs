//! The connect card, in the space: what a project reading no tracker shows, and what the board picker's Connect opens for
//! another (Design round 97, B1 to B6). One way in, the easiest this Mac knows: an account it keeps — the one whose
//! issues this project's branches name first —, else the site the project's requests link to, else a site typed. Every
//! other under Other ways: the accounts kept, then a kind to add one of. An account is everyone's; Continue and an
//! account added make this project read it.

use crate::accounts;
use crate::jira::Site;
use crate::look;
use crate::page::Page;
use crate::trackers::{self, SiteExt};
use artoo_plugin_sdk::branches::Branches;
use artoo_plugin_sdk::core::mr::Mr;
use artoo_plugin_sdk::gpui::{
    self, AnyElement, App, ClickEvent, Context, ElementId, FontWeight, SharedString, div,
    prelude::*,
};
use artoo_plugin_sdk::kit::components::{Kind, Size, button_with};
use artoo_plugin_sdk::kit::hover::{self, Hover};
use artoo_plugin_sdk::kit::{icons, px, theme, tokens};
use artoo_plugin_sdk::requests::Requests;
use std::collections::HashMap;
use std::rc::Rc;

/// Where the card starts under the bar: it grows downwards, its head staying where it is.
const TOP: f32 = 180.;

/// Whether `text` names an issue of project `key`: `PAY` in `fix/pay-412-rounding`, not in `repay-412` or `PAY-x`.
fn names_project(text: &str, key: &str) -> bool {
    let (text, key) = (text.to_lowercase(), format!("{}-", key.to_lowercase()));
    text.match_indices(&key).any(|(at, _)| {
        !(text[..at].chars().next_back()).is_some_and(char::is_alphanumeric)
            && (text[at + key.len()..].chars().next()).is_some_and(|c| c.is_ascii_digit())
    })
}

/// The hosts of the Jira issues `text` links to: `acme.atlassian.net` of `https://acme.atlassian.net/browse/PAY-412`.
fn linked_hosts(text: &str) -> Vec<String> {
    (text.split("https://").skip(1))
        .filter_map(|rest| {
            let (host, path) = rest.split_once('/')?;
            let key = path.strip_prefix("browse/")?;
            let (project, number) = key.split_once('-')?;
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
            (host.contains('.')
                && host.chars().all(plain)
                && project.starts_with(|c: char| c.is_ascii_uppercase())
                && project
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && number.starts_with(|c: char| c.is_ascii_digit()))
            .then(|| host.to_lowercase())
        })
        .collect()
}

/// The Jira site `requests` link to most and the newest request that does. A fork's is not asked: anyone may open
/// one, and a token is pasted for the site it would name.
fn linked_site(requests: &[Mr]) -> Option<(String, u64)> {
    let mut found: HashMap<String, (usize, u64)> = HashMap::new();
    for m in requests.iter().filter(|m| !m.fork) {
        let mut hosts = linked_hosts(&m.description);
        hosts.sort();
        hosts.dedup();
        for host in hosts {
            let (n, newest) = found.entry(host).or_default();
            *n += 1;
            *newest = (*newest).max(m.iid);
        }
    }
    (found.into_iter())
        .max_by_key(|(_, (n, newest))| (*n, *newest))
        .map(|(host, (_, iid))| (host, iid))
}

/// A row of the list: whose or what it is, and its button; a hairline over it after the first.
fn row(
    id: impl Into<ElementId>,
    mark: AnyElement,
    name: String,
    sub: String,
    end: AnyElement,
    first: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .min_h(px(52.))
        .pl(px(16.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .when(!first, |r| {
            r.border_t_1().border_color(theme::island_border())
        })
        .child(mark)
        .child(look::named_lines(name, sub))
        .child(end)
}

/// A group's name in the list: `Your accounts`.
fn heading(text: &'static str) -> gpui::Div {
    div()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(4.))
        .text_size(px(tokens::FONT_SIZE_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::faint())
        .child(text)
}

/// Other ways under the card, Fewer ways under the list.
fn more_button(open: bool) -> gpui::Stateful<gpui::Div> {
    let turn = if open { 0.5 } else { 0. };
    button_with("tasks-connect-ways", Kind::Outlined, Size::Row, None, "")
        .child(
            icons::icon("chevron-down")
                .size(px(14.))
                .text_color(theme::muted())
                .with_transformation(gpui::Transformation::rotate(gpui::percentage(turn))),
        )
        .child(if open { "Fewer ways" } else { "Other ways" })
}

impl Page {
    /// The accounts kept that project `project` does not read, the likeliest first, each with the project key of its
    /// that this project's branches or requests name.
    fn likely(&self, project: &str, cx: &App) -> Vec<(Site, Option<String>)> {
        let services = self.frame.services();
        let mut names: Vec<String> = (services.get::<Rc<dyn Branches>>())
            .map(|b| b.list(cx).iter().map(|r| r.name.clone()).collect())
            .unwrap_or_default();
        names.extend(self.requests(cx).into_iter().map(|m| m.source));
        let s = self.store.read(cx);
        let mut kept: Vec<(Site, Option<String>)> = (s.sites_not_in(project).into_iter())
            .map(|site| {
                let key = (s.projects_on(site.key()).into_iter())
                    .find(|k| names.iter().any(|n| names_project(n, k)));
                (site, key)
            })
            .collect();
        kept.sort_by_key(|(_, key)| key.is_none());
        kept
    }

    fn requests(&self, cx: &App) -> Vec<Mr> {
        (self.frame.services().get::<Rc<dyn Requests>>())
            .map(|r| r.list(cx))
            .unwrap_or_default()
    }

    /// What an account is called beside its site, when it is known: the email of a Jira Cloud's, `@you` on Trello.
    fn whose(&self, site: &Site, cx: &App) -> Option<String> {
        match (&site.user, site.cloud()) {
            (Some(user), true) => Some(user.clone()),
            _ => {
                let me = self.store.read(cx).me.get(site.key())?;
                Some(match site.trello() {
                    true => format!("@{}", me.id),
                    false => me.name.clone(),
                })
            }
        }
    }

    /// Continue: project `project` reads the account `key`, its boards shown.
    fn use_account(&mut self, project: &str, key: &str, cx: &mut Context<Self>) {
        let linked = self
            .store
            .update(cx, |s, cx| s.link(project, key, true, cx));
        if let Err(why) = linked {
            self.frame.error(why.into(), cx);
        }
        self.connected(cx);
    }

    /// Other ways and back; what was being typed goes with it.
    pub(crate) fn toggle_ways(&mut self, cx: &mut Context<Self>) {
        self.connect_ways = !self.connect_ways;
        if let Some(accounts) = self.accounts.clone() {
            accounts.update(cx, |a, cx| a.close_in_space(cx));
        }
        cx.notify();
    }

    /// The accounts kept and the kinds one can be added of.
    fn ways_list(
        &mut self,
        project: &str,
        more: bool,
        kept: &[(Site, Option<String>)],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut list = look::list();
        if !kept.is_empty() {
            list = list.child(heading("Your accounts"));
        }
        for (n, (site, _)) in kept.iter().enumerate() {
            let key = site.key().to_owned();
            // The one suggested is the list's one filled button, unless the project reads a tracker already.
            let look = match n == 0 && !more {
                true => Kind::Primary,
                false => Kind::Outlined,
            };
            let project = project.to_owned();
            let id = SharedString::from(format!("tasks-use-{key}"));
            let end = button_with(id, look, Size::Row, None, "Continue")
                .tip("Read its boards in this project")
                .on_click({
                    let key = key.clone();
                    cx.listener(move |p, _: &ClickEvent, _, cx| p.use_account(&project, &key, cx))
                });
            let sub = self.whose(site, cx).unwrap_or_else(|| site.tracker());
            list = list.child(row(
                SharedString::from(format!("tasks-account-{key}")),
                accounts::mark(&trackers::kind(&site.kind)).into_any_element(),
                site.named(),
                sub,
                end.into_any_element(),
                n == 0,
            ));
        }
        if !kept.is_empty() {
            list = list.child(heading("Another account"));
        }
        // Jira first, as the most asked for; the others as they claim hosts.
        let mut kinds = trackers::kinds();
        kinds.sort_by_key(|k| k.id != trackers::JIRA);
        for (n, kind) in kinds.into_iter().enumerate() {
            let sub = match kind.id.as_str() {
                trackers::JIRA => "Cloud or your company’s own".to_owned(),
                trackers::TRELLO => "trello.com".to_owned(),
                _ => format!("From the {} plugin", kind.name),
            };
            let (kind_id, project) = (kind.id.clone(), project.to_owned());
            let id = SharedString::from(format!("tasks-add-{}", kind.id));
            let end = button_with(id, Kind::Outlined, Size::Row, None, "Add").on_click(
                cx.listener(move |p, _: &ClickEvent, _, cx| {
                    p.connect_ways = false;
                    if let Some(accounts) = p.accounts.clone() {
                        accounts.update(cx, |a, cx| a.open_in_space(&kind_id, project.clone(), cx));
                    }
                    cx.notify();
                }),
            );
            list = list.child(row(
                SharedString::from(format!("tasks-kind-{}", kind.id)),
                accounts::mark(&kind).into_any_element(),
                kind.name.clone(),
                sub,
                end.into_any_element(),
                n == 0,
            ));
        }
        list.into_any_element()
    }

    /// The connect card for project `project`; `more` when it reads a tracker already, so the board is a step back.
    pub(crate) fn connect_page(
        &mut self,
        project: &str,
        more: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kept = self.likely(project, cx);
        // Whose account it is, read once where the account itself does not say.
        let unsaid: Vec<Site> = (kept.iter())
            .map(|(site, _)| site)
            .filter(|s| !s.cloud())
            .cloned()
            .collect();
        if !kept.is_empty() {
            self.store.update(cx, |s, cx| {
                s.read_boards(cx);
                s.read_who(&unsaid, cx);
            });
        }
        let accounts = self.accounts.clone();
        // With no account to offer, the card asks for one by itself.
        if kept.is_empty()
            && !more
            && !self.connect_ways
            && let Some(a) = &accounts
        {
            let linked = linked_site(&self.requests(cx)).map(|(host, iid)| {
                let on_github = artoo_plugin_sdk::kit::words::github();
                (
                    host,
                    format!("Linked in {}{iid}", if on_github { '#' } else { '!' }),
                )
            });
            a.update(cx, |a, cx| a.offer_in_space(project, linked, cx));
        }
        let asked = (accounts.as_ref())
            .and_then(|a| a.update(cx, |a, cx| Some((a.space_card(cx)?, a.space_host()))));
        let name = std::path::Path::new(project)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let list = asked.is_none() && (more || self.connect_ways);
        let (host, body) = match asked {
            Some((card, host)) => (host.unwrap_or(name), card),
            None if list => (name, self.ways_list(project, more, &kept, cx)),
            None => match kept.first() {
                Some((site, on_branches)) => {
                    let kind = trackers::kind(&site.kind);
                    let edition = match (site.kind.as_str(), site.cloud()) {
                        (trackers::JIRA | "", true) => "Jira Cloud".to_owned(),
                        (trackers::JIRA | "", false) => "Jira Data Center".to_owned(),
                        _ => kind.name.clone(),
                    };
                    let sub = match on_branches {
                        Some(key) => format!("{edition} · {key} is on your branches"),
                        None => edition,
                    };
                    let (project, key) = (project.to_owned(), site.key().to_owned());
                    let card = look::card()
                        .child(look::who(
                            accounts::mark(&kind).into_any_element(),
                            self.whose(site, cx).unwrap_or_else(|| site.named()),
                            sub,
                        ))
                        .child(
                            look::wide("tasks-continue", Kind::Primary, None, "Continue", false)
                                .on_click(cx.listener(move |p, _: &ClickEvent, _, cx| {
                                    p.use_account(&project, &key, cx)
                                })),
                        );
                    (site.named(), card.into_any_element())
                }
                None => (name, div().into_any_element()),
            },
        };
        let under = match list && more {
            true => button_with(
                "tasks-connect-back",
                Kind::Outlined,
                Size::Row,
                Some(crate::glyphs::ARROW_LEFT),
                "Back to the boards",
            )
            .on_click(cx.listener(|p, _: &ClickEvent, _, cx| p.connected(cx))),
            false => more_button(list)
                .on_click(cx.listener(|p, _: &ClickEvent, _, cx| p.toggle_ways(cx))),
        };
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
                    .pt(px(TOP))
                    .pb(px(40.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(40.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(tokens::RADIUS_LG))
                            .bg(theme::overlay(6))
                            .child(
                                icons::icon("check-square")
                                    .size(px(20.))
                                    .text_color(theme::muted()),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .mb(px(4.))
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child("Connect to see tasks"),
                    )
                    .child(
                        div()
                            .mb(px(18.))
                            .w_full()
                            .max_w(px(look::LIST))
                            .flex()
                            .justify_center()
                            .text_size(px(12.5))
                            .font_family(theme::code_font())
                            .text_color(theme::muted())
                            .child(hover::name("tasks-connect-host", host)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .max_w(px(if list { look::LIST } else { look::CARD }))
                            .child(body),
                    )
                    .child(under.mt(px(12.))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_names_a_project_by_its_issues() {
        assert!(names_project("fix/pay-412-rounding", "PAY"));
        assert!(names_project("PAY-412", "PAY"));
        assert!(!names_project("fix/repay-412", "PAY"));
        assert!(!names_project("pay-later", "PAY"));
    }

    #[test]
    fn the_site_linked_most_is_offered_a_forks_never() {
        let mr = |iid: u64, fork: bool, description: &str| Mr {
            iid,
            fork,
            description: description.into(),
            ..Default::default()
        };
        let acme = "Closes https://acme.atlassian.net/browse/PAY-412.";
        assert_eq!(
            linked_site(&[
                mr(398, false, acme),
                mr(390, false, acme),
                mr(401, false, "https://jira.acme.dev/browse/OPS-1"),
                mr(402, true, "https://acme-atlassian.example/browse/PAY-1"),
            ]),
            Some(("acme.atlassian.net".into(), 398))
        );
        let none = [
            "https://acme.dev/browse/readme-1",
            "https://acme.dev/x/PAY-1",
            "PAY-412",
        ];
        assert!(none.iter().all(|t| linked_hosts(t).is_empty()));
        assert!(linked_hosts("https://user@other.example/browse/PAY-1").is_empty());
    }
}
