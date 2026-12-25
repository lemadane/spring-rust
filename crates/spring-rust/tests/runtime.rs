#![cfg(feature = "macros")]
#[test]
fn main_macro_constructs_runtime_and_preserves_result() {
    #[spring_rust::main]
    async fn main() -> spring_rust::Result<usize> {
        Ok(42)
    }
    assert_eq!(main().unwrap(), 42);
}
