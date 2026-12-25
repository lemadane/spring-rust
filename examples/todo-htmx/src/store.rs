use std::sync::Mutex;

#[derive(Clone)]
pub(crate) struct Todo {
    pub id: u64,
    pub title: String,
    pub completed: bool,
}

#[derive(Default)]
struct Data {
    last_id: u64,
    todos: Vec<Todo>,
}

/// One application-owned list. Locks never cross an await point.
#[derive(Default)]
pub(crate) struct TodoStore(Mutex<Data>);

pub(crate) enum Change {
    Add(String),
    Rename(u64, String),
    Toggle(u64),
    Delete(u64),
}

#[derive(Debug)]
pub(crate) enum Problem {
    InvalidTitle,
    NotFound,
    Unavailable,
}

fn title(value: String) -> Result<String, Problem> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 200 {
        return Err(Problem::InvalidTitle);
    }
    Ok(value.to_owned())
}

impl TodoStore {
    pub fn snapshot(&self) -> Result<Vec<Todo>, Problem> {
        self.0
            .lock()
            .map(|data| data.todos.clone())
            .map_err(|_| Problem::Unavailable)
    }

    pub fn apply(&self, change: Change) -> Result<(), Problem> {
        let mut data = self.0.lock().map_err(|_| Problem::Unavailable)?;
        match change {
            Change::Add(value) => {
                let title = title(value)?;
                let id = data.last_id.checked_add(1).ok_or(Problem::Unavailable)?;
                data.last_id = id;
                data.todos.push(Todo {
                    id,
                    title,
                    completed: false,
                });
            }
            Change::Rename(id, value) => {
                let todo = data
                    .todos
                    .iter_mut()
                    .find(|todo| todo.id == id)
                    .ok_or(Problem::NotFound)?;
                todo.title = title(value)?;
            }
            Change::Toggle(id) => {
                let todo = data
                    .todos
                    .iter_mut()
                    .find(|todo| todo.id == id)
                    .ok_or(Problem::NotFound)?;
                todo.completed = !todo.completed;
            }
            Change::Delete(id) => {
                let position = data
                    .todos
                    .iter()
                    .position(|todo| todo.id == id)
                    .ok_or(Problem::NotFound)?;
                data.todos.remove(position);
            }
        }
        Ok(())
    }
}
