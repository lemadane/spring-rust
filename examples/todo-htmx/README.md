# Todo: Spring Rust + RSSR + HTMX

A small server-rendered todo application with add, edit, complete/reopen and delete
operations. It uses Spring Rust's application lifecycle and typed services,
[RSSR](https://github.com/lemadane/rssr) function components for HTML, and
[HTMX](https://htmx.org/docs/) for updates without page reloads.

From the workspace root:

```sh
cargo run -p todo-htmx -- --server.port=8765
```

Open **http://127.0.0.1:8765/**. To choose another port:

```sh
cargo run -p todo-htmx -- --server.port=9090
```

No database, Node.js build, Java runtime, or browser CDN connection is needed.
The initial Cargo build needs network access to fetch dependencies, including the
pinned RSSR Git revision. Tasks are held in one shared in-memory list; restarting
clears them. This is a local unauthenticated demo, not a private multi-user service;
authentication and CSRF protections are not implemented here.

## How the pieces fit

- `src/main.rs` loads configuration/logging and runs Spring Rust.
- `src/lib.rs` registers `TodoStore`, defines `#[rest_controller]` routes and adapts
  RSSR HTML into Axum responses. The generated router receives a 16 KiB body limit;
  `.require::<TodoStore>()` validates its injected dependency before serving.
- `src/store.rs` owns the list behind a mutex. No locks cross an await point.
- `src/views.rs` composes `page` → `board` → `todo_row` using RSSR `html!` functions.
- `static/` holds the embedded stylesheet and vendored HTMX 2.0.11.
- `tests/http.rs` tests routes, mutations, validation, escaping and fallback behavior.

The initial GET returns a full HTML document. Forms include regular `action` and
`method` attributes plus `hx-post`. HTMX sends `HX-Request: true`; the server returns
only `#todo-board`, replacing that section with `outerHTML`. The counts, empty state,
form and rows therefore update together. Successful adds clear the add input. A
board update also closes edit forms and replaces any unsaved inputs inside the board.

HTMX synchronizes board actions with `hx-sync` and disables action buttons during
requests. The page config enables swapping validation (422) and missing-task (404)
responses, so errors appear inline. RSSR escapes titles in both text and attributes;
`RawHtml` is used only to combine already-rendered components, never raw user input.

With JavaScript disabled, successful form submissions return a 303 redirect to
`/todos`; validation returns a full page. HTMX history restoration also receives a
full document. HTML responses use `Vary` and `Cache-Control: no-store` to prevent
mixing page and fragment responses.

| Method | Route | Behavior |
| --- | --- | --- |
| GET | `/` or `/todos` | Page, or board for an HTMX request |
| POST | `/todos` | Add form field `title` |
| POST | `/todos/{id}/edit` | Rename with form field `title` |
| POST | `/todos/{id}/toggle` | Complete/reopen |
| POST | `/todos/{id}/delete` | Delete |
| GET | `/static/app.css` | Embedded CSS |
| GET | `/static/htmx-2.0.11.min.js` | Embedded HTMX |

Titles are trimmed and must contain 1–200 Unicode characters. Unknown IDs return
404. Each application instance starts with an empty list. No persistence, realtime
synchronization between browser tabs, or shared state between server processes is
provided. Reload another tab to see its latest state.

## Dependencies and attribution

RSSR is an example-only dependency pinned to commit
`2c3a7f2108b563aca933c6602818cca90f6796f0`; neither framework crates nor other
examples depend on it. Cargo.lock records RSSR and its macro crate.

HTMX 2.0.11 was downloaded from
`https://cdn.jsdelivr.net/npm/htmx.org@2.0.11/dist/htmx.min.js` and is served locally.
Its Zero-Clause BSD license is retained in `static/HTMX-LICENSE`. Change the pinned
version, asset, route and script URL together when updating it. CSS and JavaScript
are embedded at compile time, so rebuild after changing them.

## Verification

```sh
cargo test -p todo-htmx
cargo clippy -p todo-htmx --all-targets -- -D warnings
```

An optional real-browser check starts its own isolated server, checks HTMX CRUD and
inline errors without page reloads, repeats CRUD with JavaScript disabled, then tests
a mobile viewport. It always stops its server. Node.js/Playwright are only needed for
this development check, not to build or run the example:

```sh
cargo build -p todo-htmx
npm install --prefix /tmp/spring-rust-browser-check playwright
/tmp/spring-rust-browser-check/node_modules/.bin/playwright install chromium
NODE_PATH=/tmp/spring-rust-browser-check/node_modules node scripts/todo-browser.cjs
```

Set `CHROME_PATH` to use an existing Chrome executable, and optionally
`TODO_SCREENSHOT=/tmp/todo.png` to save a desktop screenshot.
