//! The small marks every view of an issue draws, as the design's (`tasks.css`): its kind's square, its priority, its
//! state's chip, a person, an epic's lozenge, a label's pill, how far its sub-tasks are, a group's state mark.

use crate::model::{Epic, Person, State};
use artoo_plugin_sdk::gpui::{
    self, AnyElement, Div, FontWeight, Hsla, SharedString, Stateful, div, prelude::*,
};
use artoo_plugin_sdk::kit::components::{self, Kind, Size};
use artoo_plugin_sdk::kit::hover::{self, Hover};
use artoo_plugin_sdk::kit::{controls, discussion, icons, px, theme, tokens};

/// Tasks' glyph, its tab's and its notices' in the Inbox: the design's square with a check (the owner, 2026-11-27).
pub const TASKS_ICON: &str = crate::glyphs::SQUARE_CHECK;

/// A colour as the marks mix it: `c` at `alpha`.
pub fn tint(c: impl Into<Hsla>, alpha: f32) -> Hsla {
    let c: Hsla = c.into();
    c.opacity(alpha)
}

/// The blue the tracker's In progress wears (the design's `--info`).
pub fn info() -> Hsla {
    theme::accent().into()
}

/// A kind's colour, The Design's `--type-*`: a bug red, a story green, a task the info blue, a sub-task grey, an epic the
/// first code colour.
pub fn kind_color(kind: &str, subtask: bool) -> Hsla {
    match kind.to_lowercase().as_str() {
        _ if subtask => theme::muted().into(),
        "bug" => theme::removed().into(),
        "story" => theme::added().into(),
        "task" => theme::info().into(),
        "epic" => theme::code(1),
        _ => theme::muted().into(),
    }
}

/// A kind's glyph, where one is drawn alone (the key card): the same as its square's.
pub fn kind_glyph(kind: &str, subtask: bool) -> &'static str {
    match kind.to_lowercase().as_str() {
        _ if subtask => "list-checks",
        "bug" => "bug",
        "story" => "bookmark",
        "task" => "check",
        "epic" => "layers",
        _ => "circle-dot",
    }
}

/// A kind's square, 10 px in its colour (Design's `tty`, Jira's colours): what kind of issue it is, said on hover.
pub fn kind_mark(kind: &str, subtask: bool) -> Div {
    div()
        .flex_none()
        .size(px(10.))
        .rounded(px(3.))
        .bg(kind_color(kind, subtask))
}

/// A priority's arrow and colour: `↑` red for High and over, `=` amber for Medium, `↓` blue for Low and under.
pub fn priority_of(name: &str) -> (&'static str, Hsla) {
    match name.to_lowercase().as_str() {
        "highest" | "blocker" | "critical" | "high" | "major" => ("↑", theme::removed().into()),
        "low" | "lowest" | "minor" | "trivial" => ("↓", info()),
        _ => ("=", theme::warning().into()),
    }
}

/// How many of a priority's three bars are lit: High and over 3, Medium 2, Low and under 1.
fn priority_level(name: &str) -> usize {
    match name.to_lowercase().as_str() {
        "highest" | "blocker" | "critical" | "high" | "major" => 3,
        "low" | "lowest" | "minor" | "trivial" => 1,
        _ => 2,
    }
}

/// A priority as Linear's three rising bars, the ones above it dimmed (Design's `prg`), then its name unless `word`
/// is false.
pub fn priority(name: &str, word: bool) -> Div {
    let lit = priority_level(name);
    let bars = div()
        .flex_none()
        .size(px(14.))
        .flex()
        .items_end()
        .justify_center()
        .gap(px(1.))
        .pb(px(1.))
        .children((0..3).map(|i| {
            div()
                .w(px(3.))
                .h(px(3. + i as f32 * 3.))
                .rounded(px(1.))
                .bg(theme::body())
                .when(i >= lit, |d| d.opacity(0.28))
        }));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(bars)
        .when(word, |d| d.child(name.to_owned()))
}

/// A state's colour, Design's `--state-*`: to do the text's second shade, in progress amber, in review green, done
/// the accent.
pub fn state_color(state: &State) -> Hsla {
    let review = state.name.to_lowercase().contains("review");
    match state.category.as_str() {
        "done" => theme::accent().into(),
        _ if review => theme::added().into(),
        "indeterminate" => theme::warning().into(),
        _ => theme::muted().into(),
    }
}

/// A state's chip: its name and ▾ on a tint of its colour, ringed while its menu is open (`on`) or a move was
/// refused (`bad`).
pub fn state_chip(
    id: impl Into<SharedString>,
    state: &State,
    on: bool,
    bad: bool,
    small: bool,
) -> gpui::Stateful<Div> {
    let c = state_color(state);
    div()
        .id(id.into())
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(if small { 18. } else { 22. }))
        .pl(px(8.))
        .pr(px(4.))
        .rounded(px(4.))
        .bg(tint(c, 0.16))
        .text_color(c)
        .text_size(px(if small { 11. } else { 12. }))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(on, |d| d.border_1().border_color(c))
        .when(bad, |d| d.border_1().border_color(theme::removed()))
        .hover(move |s| s.border_1().border_color(c))
        .child(display_state(&state.name))
        .child(icons::icon("chevron").size(px(11.)).text_color(c))
}

/// A state's name as the board says it: `In Progress` as `In progress`.
pub fn display_state(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for (i, word) in name.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
            out.push_str(&word.to_lowercase());
        } else {
            out.push_str(word);
        }
    }
    out
}

/// Someone's face: their initial on their colour, the accent for you.
pub fn face(name: &str, me: bool, size: f32) -> Div {
    // You are `Y`, as The Design's faces draw you (its 120, 168: `Y J K E`).
    discussion::avatar(if me { "You" } else { name }, me, size)
}

/// An epic's colour from the tracker's palette (1–14) on the code colours; the first when none is said.
pub fn epic_color(epic: &Epic) -> Hsla {
    // The hue of its name, as The Design's `.tag` colours an epic everywhere (its 121, 156).
    theme::identity(&epic.name).0.into()
}

/// An epic's chip: The Design's `.tag`, a dot in the hue of its name, the name in a hairline round (its 121, 156), ending
/// in … past 200 px or where its row ends; its key and the whole on a long hover.
pub fn epic_lozenge(epic: &Epic) -> Stateful<Div> {
    let id = SharedString::from(format!("epic-{}", epic.key));
    // A name kept from before it was read whole may be empty: no chip drawn round nothing.
    if epic.name.trim().is_empty() {
        return div().id(id).flex_none();
    }
    div()
        .id(id)
        .tip(format!("Epic {} {}", epic.key, epic.name))
        .flex()
        .min_w_0()
        .max_w(px(200.))
        .overflow_hidden()
        .child(components::tag(epic.name.clone()))
}

/// A label: the kit's tag, a dot in the hue of its name (Design's `.tag`).
pub fn pill(text: &str) -> Div {
    components::tag(text.to_owned())
}

/// How far the sub-tasks are: a 64 px bar, green to `done` of `all`.
pub fn progress(done: usize, all: usize) -> Div {
    let part = if all == 0 {
        0.
    } else {
        done as f32 / all as f32
    };
    div()
        .flex_none()
        .w(px(64.))
        .h(px(4.))
        .rounded_full()
        .bg(theme::hover())
        .overflow_hidden()
        .child(div().h_full().w(px(64. * part)).bg(theme::added()))
}

/// The faint dot between facts.
pub fn sep() -> Div {
    div().flex_none().text_color(theme::faint()).child("·")
}

/// An issue's key, in code's font.
pub fn key(text: &str) -> Div {
    div()
        .flex_none()
        .font_family(theme::code_font())
        .text_size(px(12.))
        .text_color(theme::muted())
        .child(text.to_owned())
}

/// A state as Linear's ring (Design's `stg`, rounds 78 and 79): To do a dashed ring, In progress its right half
/// filled, In review three quarters, Done filled with its tick; a kanban board's Backlog a box of rows.
pub fn state_mark(state: &State, size: f32) -> Div {
    let c = state_color(state);
    let review = state.name.to_lowercase().contains("review");
    let backlog = state.name.eq_ignore_ascii_case("backlog");
    let ring = (size * 0.8).round();
    let pie = (size * 4. / 7.).round();
    // The ring, and in it a disc of `parts` (the right half; with the bottom-left quarter, three quarters).
    let ringed = |three: bool| {
        let half = pie / 2.;
        div()
            .flex_none()
            .size(px(ring))
            .rounded_full()
            .border_1()
            .border_color(c)
            .flex()
            .items_center()
            .justify_center()
            .child(
                // The right half a half-disc (its right corners round), the bottom-left quarter a quarter-disc.
                div()
                    .size(px(pie))
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left(px(half))
                            .top_0()
                            .w(px(half))
                            .h(px(pie))
                            .rounded_tr(px(half))
                            .rounded_br(px(half))
                            .bg(c),
                    )
                    .when(three, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(half))
                                .w(px(half))
                                .h(px(half))
                                .rounded_bl(px(half))
                                .bg(c),
                        )
                    }),
            )
    };
    let frame = |inner: Div| {
        div()
            .flex_none()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .child(inner)
    };
    match state.category.as_str() {
        _ if backlog => div().flex_none().child(
            icons::icon("rows")
                .size(px(size))
                .text_color(theme::muted()),
        ),
        "done" => frame(
            div()
                .size(px(ring + 1.))
                .rounded_full()
                .bg(c)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icons::icon("check")
                        .size(px(ring * 0.7))
                        .text_color(theme::base()),
                ),
        ),
        _ if review => frame(ringed(true)),
        "indeterminate" => frame(ringed(false)),
        _ => frame(
            div()
                .size(px(ring))
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(c),
        ),
    }
}

/// The mark of a blocked issue: a ring struck through, red.
pub fn blocked_mark() -> Div {
    // The struck ring as an icon, the size of the row's other glyphs (the owner, 2026-11-26: it was too small).
    div().flex_none().child(
        icons::icon("circle-slash")
            .size(px(14.))
            .text_color(theme::removed()),
    )
}

/// A small button in a line of facts: the kit's outlined button, a row's 24, its states the kit's.
pub fn small_button(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
) -> gpui::Stateful<Div> {
    components::button(id.into(), Kind::Outlined, Size::Row).child(words.into())
}

/// `small_button` as tall as the kit's filled button, for a row it shares with one: one height in a row (the owner,
/// 2026-11-26) — the kit's outlined button, a bar's 28.
pub fn button(id: impl Into<SharedString>, words: impl Into<SharedString>) -> gpui::Stateful<Div> {
    components::button(id.into(), Kind::Outlined, Size::Bar).child(words.into())
}

/// What is wrong with a field, under it.
pub fn mistake(why: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(theme::removed())
        .child(
            icons::icon("alert")
                .size(px(12.))
                .flex_none()
                .text_color(theme::removed()),
        )
        .child(div().min_w_0().child(why.into()))
}

/// A first read that failed, in the page's middle: what, why, and Try again (Design round 95, E4).
pub fn not_read(
    id: &'static str,
    title: String,
    why: String,
    again: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let again = components::button_with(id, Kind::Outlined, Size::Bar, None, "Try again")
        .tip("⌘R")
        .on_click(again);
    controls::empty_state("cloud-off", title, why, Some(again.into_any_element()))
}

/// The connect card's width, and its list's (Design round 97).
pub const CARD: f32 = 380.;
pub const LIST: f32 = 480.;

/// A card of the connect page, as the app's own sign-in card (The Design's `.st-co-c`): an edge on the faintest fill.
pub fn card() -> Div {
    list().p(px(16.)).gap(px(12.))
}

/// The connect page's list: the card's edge, its rows up to it.
pub fn list() -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(theme::island_border())
        .bg(theme::overlay(2))
}

/// Two lines, each cut at its end: a name and what is said of it.
pub fn named_lines(name: String, sub: String) -> Div {
    let id = SharedString::from(format!("lines-{name}-{sub}"));
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            hover::cut((gpui::ElementId::from(id.clone()), "name"), name)
                .text_size(px(tokens::FONT_SIZE_BODY))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::text()),
        )
        .child(
            hover::cut((gpui::ElementId::from(id), "sub"), sub)
                .text_size(px(tokens::FONT_SIZE_SMALL))
                .text_color(theme::faint()),
        )
}

/// Whose account a card is about, and what is known of it.
pub fn who(mark: AnyElement, name: String, sub: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(mark)
        .child(named_lines(name, sub))
}

/// A card's button, as wide as the card; `off`, one that cannot be pressed now.
pub fn wide(
    id: &'static str,
    kind: Kind,
    glyph: Option<&'static str>,
    words: &str,
    off: bool,
) -> gpui::Stateful<Div> {
    let button = match off {
        true => components::button_off(id, kind, Size::Bar).child(words.to_owned()),
        false => components::button_with(id, kind, Size::Bar, glyph, words),
    };
    button.w_full().h(px(32.)).justify_center()
}

/// A fold's chevron: down while open, turning a quarter to the right as it folds (#56, 1), the app's own.
#[cfg(artoo_sdk_7)]
pub fn chevron(id: impl Into<gpui::ElementId>, open: bool) -> impl IntoElement {
    artoo_plugin_sdk::kit::fold::chevron(id, open)
}

#[cfg(not(artoo_sdk_7))]
pub fn chevron(id: impl Into<gpui::ElementId>, open: bool) -> impl IntoElement {
    artoo_plugin_sdk::kit::motion::toward(
        icons::icon("chevron")
            .size(px(14.))
            .text_color(theme::faint()),
        id,
        open,
        false,
        artoo_plugin_sdk::kit::motion::FAST,
        |c, v| {
            c.with_transformation(gpui::Transformation::rotate(gpui::radians(
                -std::f32::consts::FRAC_PI_2 * (1. - v),
            )))
        },
    )
}

/// A folding head's band, rounded and on its ground while `folded`, the app's own (the owner, 2026-12-30: every fold
/// one component); the caller adds its chevron and words.
#[cfg(artoo_sdk_7)]
pub fn fold_ground(id: impl Into<gpui::ElementId>, folded: bool) -> Div {
    artoo_plugin_sdk::kit::fold::ground(id, folded)
}

#[cfg(not(artoo_sdk_7))]
pub fn fold_ground(_: impl Into<gpui::ElementId>, folded: bool) -> Div {
    div()
        .min_w_0()
        .h(px(28.))
        .pl(px(6.))
        .pr(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(tokens::RADIUS_SM))
        .when(folded, |d| d.bg(theme::overlay(3)))
}

/// Something being read or looked for: a turning ring, `words` its tooltip (the owner, 2026-12-30: a status is a glyph).
#[cfg(artoo_sdk_7)]
pub fn busy(id: impl Into<gpui::ElementId>, words: impl Into<SharedString>) -> AnyElement {
    artoo_plugin_sdk::kit::fresh::busy(id, words).into_any_element()
}

#[cfg(not(artoo_sdk_7))]
pub fn busy(id: impl Into<gpui::ElementId>, words: impl Into<SharedString>) -> AnyElement {
    div()
        .id(id.into())
        .flex_none()
        .child(
            icons::icon("loader")
                .size(px(14.))
                .text_color(theme::muted()),
        )
        .tip(words)
        .into_any_element()
}

/// A time as the design's lists say it, short: `now`, `2m`, `1h`, `1d`, then the date.
pub fn short_ago(time: i64) -> String {
    let secs = (artoo_plugin_sdk::kit::format::now() - time).max(0);
    match secs {
        0..60 => "now".to_owned(),
        60..3600 => format!("{}m", secs / 60),
        3600..86400 => format!("{}h", secs / 3600),
        86400..2_592_000 => format!("{}d", secs / 86400),
        _ => artoo_plugin_sdk::kit::format::date(time),
    }
}

/// A 24 px square button with one icon, its tooltip set by the caller: the design's icon button in a row of facts.
pub fn square_button(id: impl Into<SharedString>, icon: &'static str) -> gpui::Stateful<Div> {
    // A bin is a plain icon in the danger's colour, no frame round it (Design round 96, A5).
    if icon == "trash" {
        return components::button(id.into(), Kind::Quiet, Size::Row)
            .w(px(Size::Row.height()))
            .px(px(0.))
            .child(icons::icon(icon).size(px(14.)).text_color(theme::removed()));
    }
    // The kit's outlined button, square, its glyph in the kind's ink.
    components::button(id.into(), Kind::Outlined, Size::Row)
        .w(px(Size::Row.height()))
        .px(px(0.))
        .child(components::glyph(icon, Kind::Outlined))
}

/// `button` for what cannot be undone (Remove): the danger's colour on its tint.
pub fn danger_button(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
) -> gpui::Stateful<Div> {
    danger_frame(div().id(id.into()))
        .gap(px(4.))
        .h(px(28.))
        .px(px(10.))
        .text_size(px(13.))
        .child(words.into())
}

/// The danger's frame: its tint, deeper under the pointer, its colour for the words and glyphs.
fn danger_frame(d: gpui::Stateful<Div>) -> gpui::Stateful<Div> {
    d.flex_none()
        .flex()
        .items_center()
        .rounded(px(6.))
        .bg(theme::danger_bg())
        .text_color(theme::removed())
        .cursor_pointer()
        .hover(|s| {
            s.bg(gpui::Rgba {
                a: 0.26,
                ..theme::removed()
            })
        })
}

/// A fact of a row or a card: a glyph and, where it has one, its figure; its sentence is the tooltip.
fn fact(id: String, glyph: impl IntoElement, figure: Option<String>, tip: String) -> Stateful<Div> {
    bare_fact(id, glyph, figure).tip(tip)
}

/// `fact` before its tooltip.
fn bare_fact(id: String, glyph: impl IntoElement, figure: Option<String>) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(3.))
        .child(glyph)
        .children(figure)
}

/// A priority as its arrow alone, its name the tooltip.
pub fn priority_fact(key: &str, name: &str) -> Stateful<Div> {
    fact(
        format!("prio-{key}"),
        priority(name, false),
        None,
        format!("{name} priority"),
    )
}

/// A count in a chip, as the design draws `1 of 3` in a story's or an epic's head (the owner, 2026-11-26: such counts
/// in a chip everywhere).
pub fn count_chip(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .h(px(18.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(theme::island_border())
        .text_size(px(11.))
        .text_color(theme::muted())
        .whitespace_nowrap()
        .child(text.into())
}

/// How many sub-tasks are done of all: `▤ 1/3`.
pub fn subtasks_fact(key: &str, done: usize, all: usize) -> Stateful<Div> {
    fact(
        format!("subs-{key}"),
        icons::icon("list").size(px(12.)).text_color(theme::muted()),
        Some(format!("{done}/{all}")),
        format!("{done} of {all} sub-tasks done"),
    )
}

/// How many comments an issue has.
pub fn comments_fact(key: &str, n: usize) -> Stateful<Div> {
    fact(
        format!("cmts-{key}"),
        icons::icon("message")
            .size(px(12.))
            .text_color(theme::muted()),
        Some(n.to_string()),
        format!("{n} comment{}", if n == 1 { "" } else { "s" }),
    )
}

/// What blocks an issue: the struck ring alone, who blocks it and its state the tooltip.
pub fn blocked_fact(key: &str, by: &crate::model::Brief) -> Stateful<Div> {
    let (title, line) = blocked_tip(by);
    bare_fact(format!("blk-{key}"), blocked_mark(), None).tip_two(title, line)
}

/// What blocks an issue, in its row: the struck ring and `Blocked by PAY-412` in a red-edged chip, who blocks it and
/// its state the tooltip (Design round 78, A1).
pub fn blocked_chip(key: &str, by: &crate::model::Brief) -> Stateful<Div> {
    let (title, line) = blocked_tip(by);
    div()
        .id(SharedString::from(format!("blk-{key}")))
        .flex_none()
        .h(px(20.))
        .px(px(7.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded_full()
        .border_1()
        .border_color(tint(theme::removed(), 0.5))
        .text_size(px(11.))
        .text_color(theme::removed())
        .child(
            icons::icon("circle-slash")
                .size(px(12.))
                .text_color(theme::removed()),
        )
        .child(format!("Blocked by {}", by.key))
        .tip_two(title, line)
}

/// What a blocked mark says: who blocks, then that issue's summary and state.
pub fn blocked_tip(by: &crate::model::Brief) -> (String, String) {
    (
        format!("Blocked by {}", by.key),
        format!("{} · {}", by.summary, display_state(&by.state.name)),
    )
}

/// The board layout's glyph: a frame in columns, drawn since the kit has no icon of it.
pub fn board_glyph(size: f32) -> Div {
    board_glyph_in(size, theme::text())
}

/// `board_glyph` in colour `line`: a board's row in Boards draws it quiet.
pub fn board_glyph_in(size: f32, line: gpui::Rgba) -> Div {
    // A kanban's columns, each as tall as what it holds (Lucide's `square-kanban`): not the diff's Split, two equal
    // panes (one glyph, one thing: Design's components review, DESIGN-RULES 2.3).
    let inner = size - 2.;
    let bar = move |tall: f32| {
        div()
            .flex_none()
            .w(px(1.5))
            .h(px((inner * tall).round()))
            .rounded_full()
            .bg(line)
    };
    div()
        .flex_none()
        .size(px(inner))
        .rounded(px(3.))
        .border_1()
        .border_color(line)
        .flex()
        .items_start()
        .justify_center()
        .gap(px((inner / 6.).round()))
        .pt(px((inner * 0.2).round()))
        .child(bar(0.4))
        .child(bar(0.25))
        .child(bar(0.5))
}

/// Nobody: a dashed ring with an outline of a person, as the design draws an unassigned issue.
pub fn nobody(size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .border_1()
        .border_dashed()
        .border_color(theme::faint())
        .flex()
        .items_center()
        .justify_center()
        .child(
            icons::icon("user")
                .size(px(size - 6.))
                .text_color(theme::faint()),
        )
}

/// A row's or card's end: the assignee's face alone, a dashed one for nobody; who it is the tooltip.
pub fn assignee(person: Option<&Person>, me: bool, size: f32) -> Div {
    match person {
        Some(p) => face(&p.name, me, size),
        None => nobody(size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_reads_as_the_board_says_it() {
        assert_eq!(display_state("In Progress"), "In progress");
        assert_eq!(display_state("To Do"), "To do");
        assert_eq!(display_state("Done"), "Done");
    }
}
