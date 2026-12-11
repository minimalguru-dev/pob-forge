//! PoE2 1.0 (PoB 0.25): the third weapon set Manifold Master grants and
//! multiple choice passives (Lessons in War), through the bridge.

use std::path::PathBuf;

use pob_engine::{Engine, EngineConfig};
use serde_json::{Value, json};

fn pob_root() -> Option<PathBuf> {
    if let Ok(root) = std::env::var("POB_ROOT") {
        return Some(PathBuf::from(root));
    }
    let local = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/pob");
    local.join("Launch.lua").is_file().then_some(local)
}

const MANIFOLD_MASTER: u64 = 50042;
const LESSONS_IN_WAR: u64 = 635;

#[test]
fn third_weapon_set_and_multiple_choice_nodes() {
    let Some(root) = pob_root() else {
        eprintln!("skipping: no PoB data (run pob-sync or set POB_ROOT)");
        return;
    };
    let user_dir = std::env::temp_dir().join(format!("pob-engine-poe2-sets-{}", std::process::id()));
    let engine = Engine::boot(EngineConfig { pob_root: root, user_dir: user_dir.clone(), cache_dir: None, data_dir: None }).expect("boot");
    if engine.call("version", &Value::Null).unwrap()["game"] != "poe2" {
        eprintln!("skipping: PoE2 only");
        return;
    }
    engine.call("new_build", &json!({})).unwrap();
    let state = engine.call("get_tree_state", &Value::Null).unwrap();
    if state["treeVersion"] != "1_0" {
        eprintln!("skipping: the newest PoE2 tree is {}, not 1_0", state["treeVersion"]);
        return;
    }

    // Two sets until something grants a third.
    let slots = engine.call("list_slots", &Value::Null).unwrap();
    assert_eq!(slots["weaponSetCount"], 2);
    assert_eq!(slots["weaponSet"], 1);
    assert!(engine.call("set_weapon_set", &json!({ "set": 3 })).is_err());
    let slots = engine.call("set_weapon_set", &json!({ "set": 2 })).unwrap();
    assert_eq!(slots["weaponSet"], 2);
    assert_eq!(slots["useSecondWeaponSet"], true);
    engine.call("set_weapon_set", &json!({ "set": 1 })).unwrap();

    // Manifold Master: "Gain an additional Weapon Set". The click picks Master at Arms.
    let state = engine.call("tree_click", &json!({ "id": MANIFOLD_MASTER, "confirm": "reset" })).unwrap();
    assert!(state["allocatedNodes"].as_array().unwrap().contains(&json!(MANIFOLD_MASTER)), "{state}");
    assert_eq!(state["ascendClassName"], "Master at Arms");
    assert_eq!(state["weaponSetCount"], 3);
    let slots = engine.call("list_slots", &Value::Null).unwrap();
    assert_eq!(slots["weaponSetCount"], 3);
    let names: Vec<&str> = slots["slots"].as_array().unwrap().iter().filter_map(|s| s["slot"].as_str()).collect();
    assert!(names.contains(&"Weapon 1 Set 3"), "{names:?}");
    let slots = engine.call("set_weapon_set", &json!({ "set": 3 })).unwrap();
    assert_eq!(slots["weaponSet"], 3);
    assert_eq!(slots["useSecondWeaponSet"], false);

    // A point in weapon set III, then the main tree again.
    let state = engine.call("get_tree_state", &Value::Null).unwrap();
    assert_eq!(state["weaponSet3PointsUsed"], 0);
    engine.call("set_weapon_set", &json!({ "set": 1 })).unwrap();

    // Lessons in War asks which warband to take, then allocates with it.
    let ask = engine.call("tree_click", &json!({ "id": LESSONS_IN_WAR })).unwrap();
    assert_eq!(ask["needsVariant"], true, "{ask}");
    let options = ask["options"].as_array().unwrap();
    assert_eq!(options.len(), 3);
    assert!(options.iter().any(|o| o["name"] == "Redblade"));
    let mutewind = options.iter().find(|o| o["name"] == "Mutewind").unwrap()["effect"].clone();
    let state = engine.call("tree_click", &json!({ "id": LESSONS_IN_WAR, "variant": mutewind })).unwrap();
    assert!(state["allocatedNodes"].as_array().unwrap().contains(&json!(LESSONS_IN_WAR)), "{state}");
    assert_eq!(state["overrides"][LESSONS_IN_WAR.to_string()]["name"], "Mutewind");

    // Switching the option keeps the node allocated.
    let redblade = options.iter().find(|o| o["name"] == "Redblade").unwrap()["effect"].clone();
    let state = engine.call("switch_variant", &json!({ "id": LESSONS_IN_WAR, "variant": redblade })).unwrap();
    assert!(state["allocatedNodes"].as_array().unwrap().contains(&json!(LESSONS_IN_WAR)));
    assert_eq!(state["overrides"][LESSONS_IN_WAR.to_string()]["name"], "Redblade");
    let ask = engine.call("switch_variant", &json!({ "id": LESSONS_IN_WAR })).unwrap();
    assert_eq!(ask["selected"], redblade);

    // The choice survives a save and reload of the build.
    let saved = engine.call("save_build_xml", &Value::Null).unwrap();
    let xml = saved.as_str().or(saved["xml"].as_str()).expect("xml");
    assert!(xml.contains("VariantOverride"), "the variant is saved");
    engine.call("load_build_xml", &json!({ "xml": xml })).unwrap();
    let state = engine.call("get_tree_state", &Value::Null).unwrap();
    assert_eq!(state["overrides"][LESSONS_IN_WAR.to_string()]["name"], "Redblade");
    let _ = std::fs::remove_dir_all(user_dir);
}
