use inference_connectors::*;
#[test]
fn versioned() {
    for bad in [
        "", "x", ".v1", " \t.v1", "x.v", "x.v0", "x.v00", "x.v-1", "x.v1a",
    ] {
        assert_eq!(DecisionId::parse(bad), Err(RequestError::Version));
    }
    assert_eq!(
        DecisionId::parse("example.pick_a_colour.v1")
            .unwrap()
            .as_str(),
        "example.pick_a_colour.v1"
    );
}

#[test]
fn versioned_id_round_trips_verbatim() {
    let id = " example.v2.pick_a_colour .v001";
    assert_eq!(DecisionId::parse(id).unwrap().as_str(), id);
}
