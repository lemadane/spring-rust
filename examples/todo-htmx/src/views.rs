use crate::store::Todo;
use rssr::{Html, RawHtml, html};

// Pass JSON as an attribute value; RSSR performs HTML escaping exactly once.
const HTMX_CONFIG: &str = r#"{
    "allowEval": false,
    "allowScriptTags": false,
    "includeIndicatorStyles": false,
    "responseHandling": [
        {"code": "204", "swap": false},
        {"code": "[23]..", "swap": true},
        {"code": "422|404", "swap": true},
        {"code": "[45]..", "swap": false, "error": true}
    ]
}"#;

pub(crate) fn page(todos: &[Todo], error: Option<&str>, draft: &str) -> Html {
    let document = html! {
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <meta name="htmx-config" content={HTMX_CONFIG}/>
                <title>"Little list · Spring Rust"</title>
                <link rel="stylesheet" href="/static/app.css"/>
                <script src="/static/htmx-2.0.11.min.js" defer="defer"></script>
            </head>
            <body>
                <main class="shell">
                    <header class="masthead">
                        <a class="brand" href="/">"little list"<span class="brand-dot">"."</span></a>
                        <span class="demo-label">"A SMALL RUST EXAMPLE"</span>
                    </header>
                    <section class="intro" aria-labelledby="page-title">
                        <p class="eyebrow">"ONE THING AT A TIME"</p>
                        <h1 id="page-title">"Make room for"<br/>"what matters."</h1>
                        <p class="subtitle">"A simple place for the things you want to get done."</p>
                    </section>
                    <board todos={todos} error={error} draft={draft}/>
                    <footer>
                        <p>"Made with Spring Rust, RSSR & HTMX."</p>
                        <p>"Demo mode · One shared list · Resets when the server restarts"</p>
                    </footer>
                </main>
            </body>
        </html>
    }?;
    Ok(RawHtml(format!("<!doctype html>{}", document.0)))
}

/// Full board fragments keep the list, counts, errors and form in sync in one swap.
pub(crate) fn board(todos: &[Todo], error: Option<&str>, draft: &str) -> Html {
    let completed = todos.iter().filter(|todo| todo.completed).count();
    let remaining = todos.len() - completed;
    let error = match error {
        Some(message) => html! { <p class="notice" role="alert">{message}</p> }?,
        None => html! { <></> }?,
    };
    let contents = if todos.is_empty() {
        html! {
            <div class="empty-state">
                <span class="empty-icon" aria-hidden="true">"✓"</span>
                <h3>"A fresh start."</h3>
                <p>"Add your first task above. Small steps count."</p>
            </div>
        }?
    } else {
        let mut rows = String::new();
        for todo in todos.iter().rev() {
            rows.push_str(&todo_row(todo)?.0);
        }
        // Only combine markup already rendered and escaped by RSSR.
        html! { <ul class="todo-list">{RawHtml(rows)}</ul> }?
    };
    html! {
        <section id="todo-board" class="board" aria-labelledby="list-title"
                 hx-target="#todo-board" hx-swap="outerHTML" hx-sync="#todo-board:drop"
                 hx-disabled-elt="#todo-board button">
            <div class="board-heading">
                <h2 id="list-title">"Your tasks"</h2>
                <span class="count" role="status" aria-live="polite">{remaining} " to do · " {completed} " done"</span>
            </div>
            {error}
            <form class="add-form" action="/todos" method="post" hx-post="/todos">
                <label class="sr-only" for="new-title">"New task"</label>
                <input id="new-title" name="title" type="text" placeholder="What would you like to get done?"
                       value={draft} required="required" maxlength="200" autocomplete="off"/>
                <button class="primary" type="submit">"Add task"<span aria-hidden="true">" +"</span></button>
            </form>
            {contents}
        </section>
    }
}

fn todo_row(todo: &Todo) -> Html {
    let toggle = format!("/todos/{}/toggle", todo.id);
    let edit = format!("/todos/{}/edit", todo.id);
    let delete = format!("/todos/{}/delete", todo.id);
    let input_id = format!("edit-title-{}", todo.id);
    let row_id = format!("todo-{}", todo.id);
    let class = if todo.completed {
        "todo completed"
    } else {
        "todo"
    };
    let label = if todo.completed {
        "Mark incomplete"
    } else {
        "Mark complete"
    };
    let pressed = if todo.completed { "true" } else { "false" };
    let mark = if todo.completed { "✓" } else { "" };
    html! {
        <li id={row_id} class={class}>
            <div class="todo-line">
                <form action={&toggle} method="post" hx-post={&toggle}>
                    <button class="check" type="submit" aria-label={label} aria-pressed={pressed}>{mark}</button>
                </form>
                <span class="todo-title">{&todo.title}</span>
                <form action={&delete} method="post" hx-post={&delete}>
                    <button class="delete" type="submit" aria-label="Delete task">"Delete"</button>
                </form>
            </div>
            <details class="edit">
                <summary>"Edit task"</summary>
                <form class="edit-form" action={&edit} method="post" hx-post={&edit}>
                    <label class="sr-only" for={&input_id}>"Task title"</label>
                    <input id={input_id} name="title" value={&todo.title} required="required" maxlength="200"/>
                    <button type="submit">"Save"</button>
                </form>
            </details>
        </li>
    }
}
