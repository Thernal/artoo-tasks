//! Tasks' own icons, beside the kit's: added as the plugin installs (`icons::add`) and drawn by their whole names,
//! `artoo-tasks/<name>`. An icon only Tasks draws is Tasks', with no change to the SDK.

use artoo_plugin_sdk::kit::{icons, lucide};

/// An icon of Tasks' by its whole name.
macro_rules! named {
    ($name:literal) => {
        concat!(env!("CARGO_PKG_NAME"), "/", $name)
    };
}

/// Tasks' glyph: its tab's and its notices' in the Inbox, the design's square with a check (Lucide's
/// square-check-big; the owner, 2026-11-27).
pub const SQUARE_CHECK: &str = named!("square-check");
/// A day: a sprint's end in the sprint picker and its head (Design round 80, A1 and A4).
pub const CALENDAR: &str = named!("calendar");
/// Clear: what is picked let go (Design round 78, A6: the people's Clear).
pub const ERASER: &str = named!("eraser");
/// The way back.
pub const ARROW_LEFT: &str = named!("arrow-left");
/// A token's test.
pub const ACTIVITY: &str = named!("activity");

/// Adds them, as the plugin installs.
pub fn add() {
    icons::add(
        env!("CARGO_PKG_NAME"),
        &[
            (
                "square-check",
                lucide!(
                    r#"<path d="M21 10.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h12.5"/>"#
                    r#"<path d="m9 11 3 3L22 4"/>"#
                ),
            ),
            (
                "calendar",
                lucide!(
                    r#"<rect width="18" height="18" x="3" y="4" rx="2"/>"#
                    r#"<path d="M16 2v4"/>"#
                    r#"<path d="M8 2v4"/>"#
                    r#"<path d="M3 10h18"/>"#
                ),
            ),
            (
                "eraser",
                lucide!(
                    r#"<path d="m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21"/>"#
                    r#"<path d="M22 21H7"/>"#
                    r#"<path d="m5 11 9 9"/>"#
                ),
            ),
            (
                "arrow-left",
                lucide!(
                    r#"<path d="m12 19-7-7 7-7"/>"#
                    r#"<path d="M19 12H5"/>"#
                ),
            ),
            (
                "activity",
                lucide!(
                    r#"<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>"#
                ),
            ),
        ],
    );
}
