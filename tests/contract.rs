use inference_connectors::*;
#[test]
fn versioned() {
    for bad in ["", "x", ".v1", "x.v", "x.v0", "x.v-1", "x.v1a"] {
        assert_eq!(DecisionId::parse(bad), Err(RequestError::Version));
    }
    assert_eq!(
        DecisionId::parse("example.pick_a_colour.v1")
            .unwrap()
            .as_str(),
        "example.pick_a_colour.v1"
    );
}
