use spring_rust::prelude::*;

struct HelloController;

#[rest_controller("/api")]
impl HelloController {
    #[get("/hello")]
    async fn hello() -> &'static str {
        "Hello, World!"
    }
}

#[spring_rust::main]
async fn main() -> Result {
    let config = ConfigLoader::from_process(".").load()?;
    init_logging(&config)?;
    Application::new()
        .config(config)
        .controller::<HelloController>()
        .health(Health::new())
        .run()
        .await
}
