use office_core::{Block, Id, Inline, Version};
use serde_json::{Value, json};

#[test]
fn generated_ids_are_monotonic_and_strict() {
    let a = Id::generate().unwrap();
    let b = Id::generate().unwrap();
    assert!(a < b);
    assert_eq!(a.to_string().parse::<Id>().unwrap(), a);
    for bad in [
        "uk",
        "81J9Z3K7Q8M2N4P6R8T0V2X4Y6",
        "01j9z3k7q8m2n4p6r8t0v2x4y6",
    ] {
        assert!(bad.parse::<Id>().is_err());
    }
}

#[test]
fn future_and_malformed_versions_are_rejected() {
    for accepted in ["0.7", "1.0", "1.241"] {
        assert!(accepted.parse::<Version>().is_ok());
    }
    for rejected in ["-1.0", "1", "2.0", "1.0.0", "01.0", "1.x"] {
        assert!(rejected.parse::<Version>().is_err());
    }
}

#[test]
fn block_and_inline_extensions_survive_model_serialization() {
    for input in [
        json!({"id":"01J9Z3K7Q8M2N4P6R8T0V2X4Y6","type":"plugin.example","content":{"future":[1,true,null]}}),
        json!({"id":"01J9Z3K7Q8M2N4P6R8T0V2X4Y6","type":"paragraph","attrs":{"style":"body","x-color":{"a":1}},"content":[{"t":"text","text":"資料","x-flag":true},{"t":"plugin.math","args":[1,2]}],"x-block":123}),
    ] {
        let block: Block = serde_json::from_value(input.clone()).unwrap();
        assert_eq!(serde_json::to_value(block).unwrap(), input);
    }
    assert!(
        serde_json::from_value::<Inline>(json!({"t":"ruby","base":"点検","ruby":Value::Null}))
            .is_err()
    );
}
