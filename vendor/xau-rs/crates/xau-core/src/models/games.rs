use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::profile::Detail;

// These types all travel over the wire from `titlehub.xboxlive.com` and
// `catalog.gamepass.com`. Both endpoints emit camelCase JSON.

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BasicAchievementDetails {
    pub current_achievements: i32,
    pub total_achievements: i32,
    pub current_gamerscore: i32,
    pub total_gamerscore: i32,
    pub progress_percentage: f64,
    pub source_version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    pub source_version: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePass {
    pub is_game_pass: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TitleHistory {
    pub last_time_played: Option<String>,
    pub visible: bool,
    pub can_hide: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct XboxTitle {
    pub title_id: Option<String>,
    pub pfn: Option<String>,
    pub bing_id: Option<String>,
    pub windows_phone_product_id: Option<String>,
    pub name: String,
    pub r#type: Option<String>,
    pub devices: Vec<String>,
    pub display_image: Option<String>,
    pub media_item_type: Option<String>,
    pub modern_title_id: Option<String>,
    pub is_bundle: bool,
    pub achievement: Option<BasicAchievementDetails>,
    pub stats: Option<Stats>,
    pub game_pass: Option<GamePass>,
    pub xbox_live_tier: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameTitle {
    pub xuid: Option<String>,
    pub titles: Vec<XboxTitle>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Title {
    pub title_id: Option<String>,
    pub pfn: Option<String>,
    pub bing_id: Option<String>,
    pub service_config_id: Option<String>,
    pub windows_phone_product_id: Option<String>,
    pub name: Option<String>,
    pub r#type: Option<String>,
    pub devices: Vec<String>,
    pub display_image: Option<String>,
    pub media_item_type: Option<String>,
    pub modern_title_id: Option<String>,
    pub is_bundle: bool,
    pub achievement: Option<BasicAchievementDetails>,
    pub title_history: Option<TitleHistory>,
    pub detail: Option<Detail>,
    pub xbox_live_tier: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TitlesList {
    pub xuid: Option<String>,
    pub titles: Vec<Title>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Image {
    #[serde(rename = "URI")]
    pub uri: Option<String>,
    pub height: i32,
    pub width: i32,
    pub caption: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Product {
    #[serde(rename = "pcPlatformPreinstallable")]
    pub pc_platform_preinstallable: bool,
    pub product_title: Option<String>,
    pub product_description: Option<String>,
    pub product_description_short: Option<String>,
    pub package_family_name: Option<String>,
    pub product_type: Option<String>,
    pub xbox_title_id: Option<String>,
    pub minimum_user_age: i32,
    pub children: Vec<Value>,
    pub categories: Vec<String>,
    pub image_box_art: Option<Image>,
    pub image_hero: Option<Image>,
    pub image_poster: Option<Image>,
    #[serde(rename = "isEAPlay")]
    pub is_ea_play: bool,
    pub store_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePassProducts {
    pub products: std::collections::BTreeMap<String, Product>,
    pub invalid_ids: Vec<Value>,
}

// ----- request bodies -----

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GameTitleRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pfns: Option<String>,
    pub title_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GamepassProductsRequest {
    pub products: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GameStat {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_id: Option<String>,
}

impl Default for GameStat {
    fn default() -> Self {
        Self {
            name: "MinutesPlayed".into(),
            title_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GameStatsRequest {
    pub arrange_by_field: String,
    pub xuids: Vec<String>,
    pub stats: Vec<GameStat>,
}

impl Default for GameStatsRequest {
    fn default() -> Self {
        Self {
            arrange_by_field: "xuid".into(),
            xuids: Vec::new(),
            stats: Vec::new(),
        }
    }
}

// The userstats batch response uses lowercase `titleid`, mixed `type`, etc.
//
// SHIPPED BUG (silent, total): the two CONTAINER structs below carried
// `#[serde(rename_all = "camelCase")]`, so they looked for
// `statListsCollection` / `arrangeByField`, while the wire sends
// `statlistscollection` / `arrangebyfield`. `StatEntry` — the one struct
// whose naming was ever checked against a real response — spells its key
// `titleid`, all lowercase, which was the tell.
//
// Combined with container-level `#[serde(default)]` and no
// `deny_unknown_fields`, the mismatch did not fail to parse: it
// deserialized into an EMPTY Vec, so `get_minutes_played_map` returned
// `Ok({})` on an HTTP 200, silently, for every xuid and every title.
//
// Everything this app does with time came through that call, so the whole
// playtime system was inert: saved plans stored an empty
// `title_min_completion_secs`, so every title fell back to the guessed
// floor; and the floor gate read our own playtime as 0 on every poll, so
// each title burned its wait cap. Across 92 run logs all 14 floor-gate
// events recorded `played_secs: 0` and not one recorded `api_outage` —
// the endpoint was answering the whole time.
//
// Rather than swap one guess for another, each field renames to the
// lowercase spelling and aliases the camel/Pascal variants, so the DTO
// parses whichever casing the service sends. `deny_unknown_fields` is
// deliberately NOT used — Xbox adds fields — so the loud check lives at
// the call site: a 200 carrying zero stat rows is logged.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StatEntry {
    #[serde(rename = "groupproperties", alias = "groupProperties")]
    pub group_properties: std::collections::BTreeMap<String, Value>,
    pub xuid: Option<String>,
    pub scid: Option<String>,
    #[serde(rename = "titleid", alias = "titleId")]
    pub title_id: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub ty: Option<String>,
    pub value: Option<String>,
    pub properties: std::collections::BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StatListCollection {
    #[serde(rename = "arrangebyfield", alias = "arrangeByField")]
    pub arrange_by_field: Option<String>,
    #[serde(rename = "arrangebyfieldid", alias = "arrangeByFieldId")]
    pub arrange_by_field_id: Option<String>,
    pub stats: Vec<StatEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameStatsResponse {
    pub groups: Vec<Value>,
    #[serde(
        rename = "statlistscollection",
        alias = "statListsCollection",
        alias = "statlistsCollection",
        alias = "StatListsCollection"
    )]
    pub stat_lists_collection: Vec<StatListCollection>,
}
