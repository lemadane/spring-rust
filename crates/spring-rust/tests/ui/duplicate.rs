use spring_rust::prelude::*;
struct Api;
#[rest_controller("/api")]
impl Api {
    #[get("/hello")]
    async fn first() {}
    #[get("/hello")]
    async fn second() {}
}
fn main() {}
