# Tasks

**Jira and Trello inside [Artoo](https://github.com/Thernal/artoo)**: your boards, sprints and issues beside the code,
the branches and the merge requests they are about.

[![Latest release](https://img.shields.io/github/v/release/Thernal/artoo-tasks?label=latest&color=4c8bf5)](https://github.com/Thernal/artoo-tasks/releases/latest)
[![Check](https://github.com/Thernal/artoo-tasks/actions/workflows/check.yml/badge.svg)](https://github.com/Thernal/artoo-tasks/actions/workflows/check.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-2da44e)](LICENSE)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Thernal/artoo-tasks/main/docs/board-light.png">
  <img src="https://raw.githubusercontent.com/Thernal/artoo-tasks/main/docs/board-dark.png" alt="A Jira board in Tasks: Sprint 34 grouped by state, the issue picked previewed beside the list">
</picture>

- **Jira** (Cloud, Server and Data Center) and **Trello**, read and written, and any tracker another plugin adds
- **Boards as a list or columns**, by state, story or epic; sprints and the backlog
- **An issue whole on one page**: edited in place, its sub-tasks, links, comments, branches and merge requests
- **Your agent on it**: start one with the issue, or note a paragraph; it reads issues and drafts new ones, and nothing
  it writes goes out without you

## Install

In Artoo: Plugins → Discover → Tasks → Install. Then open Tasks in the menu and connect your tracker
([how](#connect-a-tracker)). It needs Artoo 2.4.0 or later. It is used on macOS every day; the builds for Windows and
Linux are not tried there yet.

## What it does

### Your work

`⌃⌘5` opens the space's own page: the open issues on every board of the project, grouped by board in the boards'
order. Your face in the bar leaves yours alone; the issue picked is previewed beside the list.

### Boards

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Thernal/artoo-tasks/main/docs/columns-light.png">
  <img src="https://raw.githubusercontent.com/Thernal/artoo-tasks/main/docs/columns-dark.png" alt="The same sprint in columns: To do, In progress, In review and Done">
</picture>

- **No board ▾**, first in the bar, picks one (`⌘P`): yours lead — those with an issue assigned to you, and those you
  opened lately —, then the rest under each site; typing finds any by its name or key. The board opens as a page of its
  own, under Tasks in the menu, its sprint beside its name; **No board** goes back to your work.
- **List or columns** (`V`), grouped by state, story or epic (`G`). On the columns, a lane runs across for each story
  or epic, folding as the list's groups do.
- **The people's faces** in the bar, each leaving only that person's issues, and a filter (`⌘F`).
- **Move** an issue from its state chip (`⌥S`, the workflow's states in order; typing finds one).
- **Assign** from its face (`A`, or `I` for yourself). A toast says from whom to whom, with Undo (`⌘Z`).
- An issue's key opens it in the browser with `⌘`-click (`Ctrl` elsewhere).

### Sprints and the backlog (Jira)

- The sprint beside the board's name picks what the board shows (`S`): an active or future sprint, all active sprints
  (`A`, a group each), the Backlog (`B`, in Jira's rank, 50 issues at a time) or a past sprint, read only.
- A sprint's head shows its dates, days left, goal and progress (`24 / 78`). A board without sprints is shown whole.
- Move issues to a sprint or the Backlog (or its top) with `M`, the row's `⋯`, a right click or the preview's Sprint
  (`⌥M`). Checked issues move together; a toast says where, with Undo.
- A move Jira refuses leaves the row as it was, and a toast gives Jira's reason.

### An issue's page

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Thernal/artoo-tasks/main/docs/issue-light.png">
  <img src="https://raw.githubusercontent.com/Thernal/artoo-tasks/main/docs/issue-dark.png" alt="An issue's page: its facts, description, sub-tasks and linked issues, its branch and merge request at the right">
</picture>

- **Facts as controls:** state (by the workflow), the fields a move asks for, assignee, priority, type, epic, sprint.
- **Edited in place:** the title and the description, kept on this Mac until saved. A change someone else saved in the
  meantime is compared before yours goes.
- **Around it:** sub-tasks (`N`), linked issues (`L`), attachments (drop a file on the page), pictures where they stand
  (a click opens one in Artoo's viewer), details from the edit screen.
- **Development:** the branches and merge requests that name the issue's key.
- **Comments · Activity** at the page's foot: what was said, or Jira's changelog.
- **Comments:** write, edit, delete, reply to the last writer (`R`), mention people (`@Juniper.Hale`). `⇥` sends the
  comment to your agent instead. Every composer has Artoo's emoji picker (☺, or `⌃⌘E`).
- The key and title are selected to copy (`⌘C`); the branch name and the link are in `⋯`.

### New task

`⌥⌘N` opens a sheet over the window: project, type, epic, summary, description, assignee, priority, labels, sprint,
then whatever the project's create screen requires. `⌘↵` creates it, `⌘S` keeps a draft.

Drafts are listed a line each. Picked, a draft offers the bin, Edit (`↵`) and Create task. From a column's `+` the
new issue lands in that column's state.

### Across Artoo

| Where | What Tasks adds |
|---|---|
| **Inbox** | An issue assigned to you (also a toast), a mention of you, a change on an issue of yours. Each one can be switched off in Settings → Notifications. |
| **⌘K** | Issues by key or words, boards by name. A key not read yet (`PAY-427`) is fetched and comes first. |
| **Issue keys** | A key Tasks holds becomes a link in descriptions, branch names and Artoo's other texts, with a card: kind, state, assignee, sub-tasks, epic. |
| **Notes for your agent** | `+` on a paragraph of the description (`C`), or Note for an agent in a board's `⋯`. The agent gets its place, e.g. `PAY-412 · description · ¶4`; a click on the note goes back to that paragraph, or to the board. |

### Staying current

- What is on screen is read again when the window comes to the front, and every minute while it stays there. A line
  over the title says who changed what.
- A board's columns, epics and sprints are read again on `⌘R` or after ten minutes. News is read every three minutes.
- The last five boards are kept on this Mac (`boards.json`, yours alone) and shown at the next start before the
  tracker answers, or while it can't be reached.

### Trello

The same pages: a board's lists are its columns and states, a card is an issue (its short link is the key), its first
member the assignee. Comments with `@user` mentions, attachments, due dates, New task in the list picked, and your
notifications in the Inbox. What Trello has no place for (epics, sprints, priorities, links, sub-tasks) is not shown,
and a write of it is refused with the reason.

### Tools for agents

Through Artoo's MCP server, while Artoo runs. Nothing an agent writes goes out without you.

| Tool | What it does |
|---|---|
| `jira_issue` | Reads an issue. |
| `jira_search` | Searches issues. |
| `jira_comment` | Writes a comment that waits on the issue's page for you to post, edit or discard. |
| `jira_draft` | Writes a new issue that waits under Drafts (`Your agent`) for you to check and create. |

## Keyboard

| Keys | Where | What |
|---|---|---|
| `⌃⌘5` | anywhere | Your work |
| `⌘P` | Tasks | Pick a board |
| `V` · `G` | a board | List or columns · group by state, story or epic |
| `⌘F` | a board | Filter |
| `⌥S` | an issue | Move to a state |
| `A` · `I` | an issue | Assign · assign to yourself |
| `S` | a Jira board | Pick a sprint, then `A` all active, `B` the Backlog |
| `M` · `⌥M` | an issue | Move to a sprint or the Backlog |
| `N` · `L` | an issue's page | New sub-task · link an issue |
| `R` · `⇥` | a comment | Reply · send to your agent |
| `C` | the description | Note for your agent |
| `⌥⌘N` | anywhere | New task (`⌘↵` creates, `⌘S` keeps a draft) |
| `⌘R` | a board | Read it again |
| `⌘Z` | after a move | Undo |
| `⌃⌘E` | a composer | Emoji picker |

## Connect a tracker

A project that reads no tracker yet shows one way in, the likeliest: an account already kept that has the project's
issue keys, else the Jira site its merge requests link to, else the site to type. **Other ways** lists every account
kept and every tracker. A new account takes two steps: the site, then its token — **Make a token** opens the page
that makes one.

| Tracker | Site | Sign-in |
|---|---|---|
| Jira Cloud | `example.atlassian.net` | your email and an API token |
| Jira Server / Data Center | `jira.example.com` | a personal access token |
| Trello | `trello.com` | your API key and a token made for it (trello.com/power-ups/admin) |

An account is kept once and every project picks the ones it reads. **Connect a tracker…** in the
board picker or in `⋯` connects another, and `⋯` stops reading one; Settings → Accounts → Trackers tests, changes and
removes them.

### Where accounts are kept

`~/Library/Application Support/Artoo/plugins/artoo-tasks/accounts.txt`, one a line (a second account on the same
site has an `id=` of its own), and which a project reads in `projects.txt` beside it:

```text
https://jira.example.com
https://example.atlassian.net you@example.com
https://trello.com <your API key>
https://desk.acme.example kind=acme
```

A site of a tracker another plugin adds says its kind (`kind=acme`). While that plugin is off, the site is left out
and Settings says why. The token is the file `~/.config/tokens/<host>` (mode 600).

## A tracker of your own

A company's tracker is added by a plugin of its own, in Rust, beside Tasks. It depends on the SDK and this
repository's `api/` crate (`artoo-tasks-api`) alone, and in `install` offers its kind and how a site of it opens:

```rust
fn install(cx: &mut App) {
    let kind = TrackerKind {
        id: "acme".into(),
        name: "Acme Desk".into(),
        hosts: vec!["desk.acme.example".into()],
        unit: "project".into(),
        caps: Caps { priority: true, project_keys: true, ..Caps::NONE },
        ..Default::default()
    };
    artoo_tasks_api::offer(cx, kind, |site| Box::new(Acme { site }) as Box<dyn Tracker>);
}
```

A site on one of its hosts is then read and written through it, everywhere Jira is: boards, an issue's page, moves,
edits, comments, New task, the Inbox, ⌘K and the agents' tools. What it does not have is not drawn.

- **The model speaks Jira's words:** field ids and values as Jira's REST takes them, text in Jira's wiki markup
  (`artoo_tasks_api::wiki` converts markdown both ways).
- **Writes come as intents** (`Write::Move`, `Write::Comment`, …), which the tracker may refuse with a sentence.
- **Built and added as Tasks is** (`scripts/build.sh`, the same SDK; Settings → Plugins → Local). The kind crosses to
  Tasks as JSON through the app's services (`tasks.tracker.<id>@1`), so the two builds of the crate need not match.
- **Example:** `examples/sample-tracker`, Sample Desk, its tickets in memory on `desk.example.org`.

## Development

### Build and run

Against a released Artoo: `sh scripts/build.sh`, then Settings → Plugins → Local → Add… this folder. Against a clone
of Artoo with its SDK built in `target/debug/deps`:

```sh
ARTOO_PLUGIN_DEV="$PWD/target/debug/libartoo_tasks.dylib" path/to/artoo/target/debug/artoo
```

### Fixtures

`ARTOO_TASKS_FIXTURE=<folder>` answers from files instead of the tracker, for pictures that show no one's real work.
`python3 scripts/fixture.py` writes `fixtures/`: Jira's Payments board (two active sprints, a future one, five closed,
a Backlog of 300), the kanban boards Ledger and Platform, Wallet (no sprints), Checkout (no sprint running) and
Trello's Website relaunch.

| Knob or file | What it does |
|---|---|
| `trackers.txt` | The fixture's sites; a folder named for a host holds its answers (`_rest_api_2_issue_PAY-412.json`). |
| `writes.log` | Every write, recorded; answered from `POST_rest_api_2_issue.json` when there is one. |
| `<file>@closed.json`, `@mine`, `@words`, `@epic` | Answers for closed sprints, or JQL for yours, for words, for an epic. |
| `{"status": 400, "errorMessages": […]}` | A file that refuses. A move of PAY-418 into the future sprint is refused this way. |
| `ARTOO_TASKS_FIXTURE_SLOW=<ms>` | Each read answers that late, to see what draws while reading. |
| `ARTOO_TASKS_FIXTURE_FAIL=<part>` | Every read whose address holds it fails. |

Lists are paged by `startAt` and `maxResults` as Jira pages them.

### Tests

`sh scripts/check.sh` runs rustfmt, clippy (warnings as errors) and the tests of the plugin, its contract (`api/`) and
`examples/sample-tracker`, against the SDK of the first Artoo release in `artoo-versions.txt` (or `ARTOO_SDK=<folder>`).
The script puts the SDK and Rust's `std` on the library path, which Cargo does not do for a test binary.

CI runs the same on every push (`.github/workflows/check.yml`); a `v*` tag builds the release for each Artoo release
listed (`.github/workflows/release.yml`).

## License

MIT.
