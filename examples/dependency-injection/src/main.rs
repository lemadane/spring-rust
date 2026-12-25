use spring_rust::prelude::*;

struct GreetingRepository;
impl GreetingRepository {
    fn prefix(&self) -> &'static str {
        "Hello"
    }
}
struct GreetingService {
    repository: Arc<GreetingRepository>,
}
impl GreetingService {
    fn new(repository: Arc<GreetingRepository>) -> Self {
        Self { repository }
    }
    fn greet(&self, name: &str) -> String {
        format!("{}, {name}!", self.repository.prefix())
    }
}
struct GreetingController;
#[rest_controller("/api")]
impl GreetingController {
    #[get("/greet/{name}")]
    async fn greet(service: Inject<GreetingService>, Path(name): Path<String>) -> String {
        service.greet(&name)
    }
}
#[spring_rust::main]
async fn main() -> Result {
    let config = ConfigLoader::from_process(".").load()?;
    init_logging(&config)?;
    let repository = Arc::new(GreetingRepository);
    let service = GreetingService::new(repository.clone());
    let mut services = Services::new();
    services.shared(repository)?.singleton(service)?;
    Application::new()
        .config(config)
        .services(services)
        .controller::<GreetingController>()
        .run()
        .await
}
