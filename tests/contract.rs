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

fn options(ids: &[&str]) -> Result<Choices, RequestError> {
    Choices::new(
        ids.iter()
            .map(|id| Choice {
                id: ChoiceId((*id).into()),
                description: format!("{id}: {}", "🟢".repeat(4096)),
            })
            .collect(),
    )
}

#[test]
fn finite() {
    for ids in [
        &[][..],
        &["x"],
        &["x", "x"],
        &["x", ""],
        &["x", "é"],
        &["x", "a b"],
        &["x", "a\n"],
    ] {
        assert_eq!(options(ids).err(), Some(RequestError::Choices), "{ids:?}");
    }
    let ids = ["a", "r_2.-", "A"];
    let choices = options(&ids).unwrap();
    assert_eq!(choices.items().len(), ids.len());
    for (choice, id) in choices.items().iter().zip(ids) {
        assert_eq!(choice.id.0, id);
        assert_eq!(choice.description, format!("{id}: {}", "🟢".repeat(4096)));
    }
    assert!(options(&["A", "a"]).is_ok());
}
