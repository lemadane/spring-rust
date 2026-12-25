use spring_rust::prelude::*;

#[spring_rust::main]
async fn main() -> Result {
    let config = ConfigLoader::from_process(".").load()?;
    init_logging(&config)?;
    todo_htmx::application(config)?.run().await
}
