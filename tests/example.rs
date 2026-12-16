#![cfg(feature = "fake")]
#[path = "../examples/colour.rs"]
mod colour;
#[test]
fn unrelated_consumer() {
    assert_eq!(colour::run(), "green");
}
