use spring_rust::prelude::*;
struct Api;
#[rest_controller("/api")]
impl Api {
    #[get("/hello")]
    async fn hello(&self) -> &'static str { "hello" }
}
fn main() {}
