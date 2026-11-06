use statecraft_sim::*;
#[test]
fn legacy_saves_default_intentions_and_reject_invalid_plans() {
    let world = small_world();
    let mut value: serde_json::Value =
        serde_json::from_str(&persistence::encode(&world).unwrap()).unwrap();
    for c in value["world"]["countries"].as_array_mut().unwrap() {
        c.as_object_mut().unwrap().remove("purchase_plans");
        c.as_object_mut().unwrap().remove("public_project");
    }
    let decoded = persistence::decode(&serde_json::to_string(&value).unwrap()).unwrap();
    assert_eq!(decoded, world);
    value["world"]["countries"][0]["purchase_plans"] = serde_json::json!({"Computers":-1});
    assert!(persistence::decode(&serde_json::to_string(&value).unwrap()).is_err());
    value["world"]["countries"][0]["purchase_plans"] = serde_json::json!({});
    value["world"]["countries"][0]["public_project"] = serde_json::json!([65535, "Grid"]);
    assert!(persistence::decode(&serde_json::to_string(&value).unwrap()).is_err());
}
