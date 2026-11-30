use std::path::PathBuf;

use pob_engine::{Engine, EngineConfig};
use serde_json::{json, Value};

/// PoE1's PoB, where both items below exist; skipped (with a message) when it is not synced.
fn engine() -> Option<(Engine, PathBuf)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/pob1");
    if !root.join("Launch.lua").is_file() || !root.join("Data/TradeSiteStats.lua").is_file() {
        eprintln!("skipping: run pob-sync for PoE1");
        return None;
    }
    let user_dir = std::env::temp_dir().join(format!("pob-buy-similar-{}", std::process::id()));
    let engine = Engine::boot(EngineConfig { pob_root: root, user_dir: user_dir.clone(), cache_dir: None, data_dir: None }).unwrap();
    Some((engine, user_dir))
}

const DRAGONFANG: &str = "Item Class: Amulets\nRarity: Unique\nReplica Dragonfang's Flight\nOnyx Amulet\n--------\nRequirements:\nLevel: 56\n--------\nItem Level: 84\n--------\n+13 to all Attributes (implicit)\n--------\n+8% to all Elemental Resistances\n+3 to Level of all Vitality Gems\n7% increased Reservation Efficiency of Skills\nItems and Gems have 8% reduced Attribute Requirements\n--------\nReplica\n";

const FRACTURED: &str = "Item Class: Rings\nRarity: Rare\nDoom Knuckle\nTwo-Stone Ring\n--------\nRequirements:\nLevel: 52\n--------\nItem Level: 85\n--------\n+14% to Cold and Lightning Resistances (implicit)\n--------\n+63 to maximum Life (fractured)\n+41% to Fire Resistance\n+22 to Strength\n--------\nFractured Item\n";

fn query(engine: &Engine, raw: &str, mods: Value) -> Value {
    let r = engine.call("buy_similar_url", &json!({ "raw": raw, "league": "Standard", "listed": 1, "mods": mods })).unwrap();
    serde_json::from_str(r["query"].as_str().unwrap()).unwrap()
}

#[test]
fn skill_specific_unique_mods_are_searchable_by_their_text() {
    let Some((engine, dir)) = engine() else { return };
    let info = engine.call("buy_similar_info", &json!({ "raw": DRAGONFANG })).unwrap();
    let mods = info["mods"].as_array().unwrap();
    let i = mods.iter().position(|m| m["lines"][0].as_str().unwrap().contains("Vitality Gems")).unwrap();
    // The trade site names this stat by an index, not a stat hash, so PoB's own lookup misses it.
    assert_eq!(mods[i]["searchable"], true, "{}", mods[i]);
    assert_eq!(mods[i]["byText"], true);
    assert_eq!(mods[i]["tradeIds"], json!(["explicit.indexable_skill_64"]));
    // Mods PoB already found keep PoB's ids.
    assert!(mods.iter().filter(|m| m["byText"] == false).all(|m| m["tradeIds"].as_array().is_some_and(|ids| ids.iter().all(|id| !id.as_str().unwrap().contains("indexable")))));

    let picks: Vec<Value> = (0..mods.len()).map(|j| json!({ "checked": j == i })).collect();
    let q = query(&engine, DRAGONFANG, json!(picks));
    assert_eq!(q["stats"][0]["filters"], json!([{ "id": "explicit.indexable_skill_64" }]));
    assert_eq!(q["status"]["option"], "securable", "listed 1 is instant buyout");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_fractured_mod_is_searched_as_fractured_only_when_asked() {
    let Some((engine, dir)) = engine() else { return };
    let info = engine.call("buy_similar_info", &json!({ "raw": FRACTURED })).unwrap();
    let mods = info["mods"].as_array().unwrap();
    let i = mods.iter().position(|m| m["kinds"] == json!(["fractured"])).unwrap();
    assert_eq!(mods[i]["tradeIds"], json!(["explicit.stat_3299347043"]));

    let picks = |fractured: bool| -> Value {
        json!((0..mods.len()).map(|j| json!({ "checked": j == i, "min": 62, "fractured": fractured && j == i })).collect::<Vec<_>>())
    };
    let base = query(&engine, FRACTURED, picks(true));
    assert_eq!(base["stats"][0]["filters"], json!([{ "id": "fractured.stat_3299347043", "value": { "min": 62 } }]));
    let usual = query(&engine, FRACTURED, picks(false));
    assert_eq!(usual["stats"][0]["filters"], json!([{ "id": "explicit.stat_3299347043", "value": { "min": 62 } }]));
    let _ = std::fs::remove_dir_all(dir);
}
