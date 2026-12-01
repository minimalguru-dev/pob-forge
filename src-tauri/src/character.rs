//! A PoE1 character from a public pathofexile.com profile, by account name and without a sign-in.
//! These are the website's `character-window` endpoints, which GGG does not document. The owner chose
//! to use them and accept that (2026-12-01); see DEVELOPMENT_LOG.md.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

const HOST: &str = "https://www.pathofexile.com/";
/// pathofexile.com's profile pages only answer user agents starting with "Path of Building".
const UA: &str = "Path of Building (PoE Forge)";

/// After a 429 nothing is sent until GGG's wait is over, so a retry cannot extend the restriction.
static NOT_BEFORE: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterList {
    /// GGG's casing, which the passive and item endpoints need.
    pub account: String,
    pub characters: Vec<Value>,
}

fn realm_code(realm: &str) -> Result<&'static str, String> {
    match realm.trim().to_ascii_lowercase().as_str() {
        "" | "pc" => Ok("pc"),
        "xbox" => Ok("xbox"),
        "sony" => Ok("sony"),
        other => Err(format!("unknown realm {other:?}")),
    }
}

/// As PoB's ImportTab does: no spaces on PC, `+` for a console name's spaces, and `name-1234` read as `name#1234`.
fn normalise_account(realm: &str, name: &str) -> String {
    let name = if realm == "pc" {
        name.chars().filter(|c| !c.is_whitespace()).collect::<String>()
    } else {
        name.trim_matches(|c: char| c.is_whitespace() || c == '?').split_whitespace().collect::<Vec<_>>().join("+")
    };
    match name.rfind(['#', '-']) {
        Some(i) => format!("{}#{}", &name[..i], &name[i + 1..]),
        None => name,
    }
}

pub(crate) fn query_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Only `#` is escaped, so a console name's `+` still reads as a space.
fn account_param(account: &str) -> String {
    account.replace('#', "%23")
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(UA)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

fn wait_left() -> Option<u64> {
    let until = (*NOT_BEFORE.lock().unwrap())?;
    Some(until.checked_duration_since(Instant::now())?.as_secs() + 1)
}

async fn get(client: &reqwest::Client, url: &str) -> Result<String, String> {
    if let Some(seconds) = wait_left() {
        return Err(crate::ggg::limited(seconds));
    }
    let resp = client.get(url).send().await.map_err(|e| format!("pathofexile.com: {e}"))?;
    let status = resp.status().as_u16();
    let wait = crate::ggg::wait_from(resp.headers());
    *NOT_BEFORE.lock().unwrap() = (wait > 0).then(|| Instant::now() + Duration::from_secs(wait));
    let body = resp.text().await.map_err(|e| format!("pathofexile.com: {e}"))?;
    match status {
        200..=299 => Ok(body),
        401 | 403 => Err("That account's profile or characters tab is private, or the account does not exist.".into()),
        404 => Err("No account with that name. Include the #1234 part of the name.".into()),
        429 => Err(crate::ggg::limited(wait.max(1))),
        _ => Err(format!("pathofexile.com returned HTTP {status}")),
    }
}

pub async fn list(realm: &str, account: &str) -> Result<CharacterList, String> {
    let realm = realm_code(realm)?;
    let account = normalise_account(realm, account);
    if account.is_empty() {
        return Err("Enter an account name.".into());
    }
    let client = client()?;
    let body = get(&client, &format!("{HOST}character-window/get-characters?accountName={}&realm={realm}", account_param(&account))).await?;
    let characters: Vec<Value> = serde_json::from_str(&body).map_err(|_| "pathofexile.com sent a character list this app could not read".to_string())?;
    if characters.is_empty() {
        return Err("That account has no characters to import.".into());
    }
    // The list ignores the name's casing but the item and passive endpoints do not. The profile page
    // only corrects the casing, so if it fails the typed name is kept.
    let real = profile_name(&client, &account).await.map(|name| normalise_account(realm, &escape_non_ascii(&name))).unwrap_or(account);
    Ok(CharacterList { account: real, characters })
}

fn escape_non_ascii(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b > 127 {
            out.push_str(&format!("%{b:02X}"));
        } else {
            out.push(b as char);
        }
    }
    out
}

async fn profile_name(client: &reqwest::Client, account: &str) -> Option<String> {
    let page = match get(client, &format!("{HOST}account/view-profile/{}", account_param(account))).await {
        Ok(page) => page,
        Err(e) => {
            log::warn!("profile page for {account}: {e}");
            return None;
        }
    };
    profile_name_in(&page)
}

fn profile_name_in(page: &str) -> Option<String> {
    let marker = "/view-profile/";
    page.match_indices(marker).find_map(|(i, _)| {
        let rest = &page[i + marker.len()..];
        let end = rest.find('/')?;
        rest[end..].starts_with("/characters").then(|| rest[..end].to_string())
    })
}

pub(crate) async fn account_casing(account: &str) -> Option<String> {
    profile_name(&client().ok()?, account).await
}

/// The character as JSON text in the shape of GGG's OAuth `Character`, which `import_character` reads.
pub async fn data(realm: &str, account: &str, character: &str) -> Result<String, String> {
    let realm = realm_code(realm)?;
    let client = client()?;
    let query = format!("accountName={}&character={}&realm={realm}", account_param(account), query_value(character));
    let items = get(&client, &format!("{HOST}character-window/get-items?{query}")).await?;
    let passives = get(&client, &format!("{HOST}character-window/get-passive-skills?{query}")).await?;
    assemble(character, &items, &passives)
}

fn assemble(character: &str, items: &str, passives: &str) -> Result<String, String> {
    let unreadable = || "pathofexile.com would not return that character. Try again in a moment.".to_string();
    let mut items: Value = serde_json::from_str(items).map_err(|_| unreadable())?;
    let passives: Value = serde_json::from_str(passives).map_err(|_| unreadable())?;
    if !items.is_object() || !passives.is_object() {
        return Err(unreadable());
    }
    let mut out = match items.get_mut("character").map(Value::take) {
        Some(Value::Object(c)) => c,
        _ => serde_json::Map::new(),
    };
    out.entry("name").or_insert_with(|| Value::String(character.to_string()));
    out.insert("equipment".into(), items.get_mut("items").map(Value::take).unwrap_or_else(|| Value::Array(vec![])));
    if let Some(guardian) = items.get_mut("guardian").map(Value::take).filter(|g| !g.is_null()) {
        out.insert("guardian".into(), guardian);
    }
    out.insert("jewels".into(), passives.get("items").cloned().unwrap_or_else(|| Value::Array(vec![])));
    out.insert("passives".into(), passives);
    Ok(Value::Object(out).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_names() {
        assert_eq!(normalise_account("pc", "explosive bees-4852"), "explosivebees#4852");
        assert_eq!(normalise_account("pc", "Name#1234"), "Name#1234");
        assert_eq!(normalise_account("xbox", "  Gamer Tag#12 "), "Gamer+Tag#12");
        assert_eq!(normalise_account("pc", "plain"), "plain");
        assert_eq!(account_param("Name#1234"), "Name%231234");
    }

    #[test]
    fn realms() {
        assert_eq!(realm_code("PC"), Ok("pc"));
        assert_eq!(realm_code("sony"), Ok("sony"));
        assert!(realm_code("poe2").is_err());
    }

    #[test]
    fn profile_page_gives_the_casing() {
        let page = r#"<a href="/account/view-profile/HighCounselor-1483/characters">Characters</a>"#;
        assert_eq!(profile_name_in(page).as_deref(), Some("HighCounselor-1483"));
        assert_eq!(profile_name_in("<a href=\"/account/view-profile/x\">"), None);
        assert_eq!(escape_non_ascii("Ä#1"), "%C3%84#1");
    }

    #[test]
    fn assembles_the_oauth_shape() {
        let items = r#"{"items":[{"id":"a","inventoryId":"Helm"}],"character":{"name":"Reave","class":"Slayer","league":"Standard","level":96}}"#;
        let passives = r#"{"hashes":[1,2],"items":[{"id":"j","inventoryId":"PassiveJewels"}],"mastery_effects":{}}"#;
        let c: Value = serde_json::from_str(&assemble("Reave", items, passives).unwrap()).unwrap();
        assert_eq!(c["name"], "Reave");
        assert_eq!(c["class"], "Slayer");
        assert_eq!(c["equipment"][0]["inventoryId"], "Helm");
        assert_eq!(c["jewels"][0]["id"], "j");
        assert_eq!(c["passives"]["hashes"][1], 2);
        assert!(c.get("guardian").is_none());
        let no_character = assemble("Named", r#"{"items":[]}"#, r#"{"hashes":[]}"#).unwrap();
        assert!(no_character.contains(r#""name":"Named""#));
        assert!(assemble("x", "false", "{}").is_err());
        assert!(assemble("x", "<html>", "{}").is_err());
    }

    /// Live, against pathofexile.com: `POB_FORGE_TEST_ACCOUNT=name#1234 cargo test -p pob-forge --lib live_public_profile -- --ignored`.
    /// `POB_FORGE_TEST_OUT` saves the most recently played character's JSON for `pobctl`.
    #[tokio::test]
    #[ignore = "network; needs POB_FORGE_TEST_ACCOUNT"]
    async fn live_public_profile() {
        pob_engine::install_tls_provider();
        let account = std::env::var("POB_FORGE_TEST_ACCOUNT").expect("POB_FORGE_TEST_ACCOUNT");
        let typed = account.to_lowercase().replace('#', "-");
        let list = list("pc", &typed).await.unwrap();
        println!("account {} ({} characters)", list.account, list.characters.len());
        let newest = list.characters.iter().max_by_key(|c| c["lastLoginTime"].as_u64().unwrap_or(0)).unwrap();
        let name = newest["name"].as_str().unwrap();
        let json = data("pc", &list.account, name).await.unwrap();
        let character: Value = serde_json::from_str(&json).unwrap();
        println!("{name}: {} items, {} passives", character["equipment"].as_array().unwrap().len(), character["passives"]["hashes"].as_array().unwrap().len());
        if let Ok(out) = std::env::var("POB_FORGE_TEST_OUT") {
            std::fs::write(out, &json).unwrap();
        }
    }
}
