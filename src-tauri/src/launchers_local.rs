use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "windows")]
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
#[cfg(target_os = "windows")]
use winreg::RegKey;

use crate::models::{Game, GameDetails};

struct CuratedAsset {
    hero_url: &'static str,
    cover_url: &'static str,
    description: &'static str,
    developer: &'static str,
    publisher: &'static str,
    genres: &'static [&'static str],
    screenshots: &'static [&'static str],
}

fn curated_asset_for_key(key: &str) -> Option<&'static CuratedAsset> {
    let norm = key.trim().to_ascii_lowercase();
    if norm.contains("valorant") {
        return Some(&CuratedAsset {
            hero_url: "https://media.valorant-api.com/maps/7eaecc1b-4337-bbf6-6ab9-04b8f06b3319/splash.png",
            cover_url: "https://media.valorant-api.com/agents/add6443a-41bd-e414-f6ad-e58d267f4e95/fullportrait.png",
            description: "Jeu de tir tactique 5v5 basé sur les compétences d'agents, mêlant précision balistique et capacités uniques.",
            developer: "Riot Games",
            publisher: "Riot Games",
            genres: &["FPS tactique", "Compétitif", "Action"],
            screenshots: &[
                "https://media.valorant-api.com/maps/7eaecc1b-4337-bbf6-6ab9-04b8f06b3319/splash.png",
                "https://media.valorant-api.com/maps/2bee0dc9-4ffe-519b-1cbd-7fbe763a6047/splash.png",
                "https://media.valorant-api.com/maps/e2ad5c54-4114-a870-9641-8ea21279579a/splash.png",
            ],
        });
    }
    if norm.contains("league_of_legends") || norm.contains("league of legends") {
        return Some(&CuratedAsset {
            hero_url: "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/Jinx_0.jpg",
            cover_url: "https://ddragon.leagueoflegends.com/cdn/img/champion/loading/Jinx_0.jpg",
            description: "MOBA stratégique en 5 contre 5 avec plus de 160 champions aux mécaniques uniques dans la Faille de l'invocateur.",
            developer: "Riot Games",
            publisher: "Riot Games",
            genres: &["MOBA", "Stratégie", "Compétitif"],
            screenshots: &[
                "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/Jinx_0.jpg",
                "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/Ahri_0.jpg",
                "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/Yasuo_0.jpg",
                "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/Lux_0.jpg",
            ],
        });
    }
    if norm.contains("minecraft") {
        return Some(&CuratedAsset {
            hero_url: "https://www.minecraft.net/content/dam/minecraftnet/games/minecraft/key-art/Homepage_Discover-our-games_MC-Vanilla-KeyArt_864x864.jpg",
            cover_url: "https://www.minecraft.net/content/dam/games/minecraft/key-art/Games_Subnav_Minecraft-300x465.jpg",
            description: "Jeu bac à sable emblématique d'exploration, construction et survie dans un monde infini en blocs.",
            developer: "Mojang Studios",
            publisher: "Xbox Game Studios",
            genres: &["Sandbox", "Survie", "Aventure"],
            screenshots: &[
                "https://www.minecraft.net/content/dam/minecraftnet/games/minecraft/key-art/Homepage_Discover-our-games_MC-Vanilla-KeyArt_864x864.jpg",
            ],
        });
    }
    if norm.contains("roblox") {
        return Some(&CuratedAsset {
            hero_url: "https://images.rbxcdn.com/d66ae37d46e00a1ecacfe9531986690a.jpg",
            cover_url: "https://images.rbxcdn.com/c83761712c58384892d63501cad3a1ee",
            description: "Plateforme mondiale de création et d'expériences multijoueurs générées par la communauté.",
            developer: "Roblox Corporation",
            publisher: "Roblox Corporation",
            genres: &["Sandbox", "Multijoueur", "Création"],
            screenshots: &[
                "https://images.rbxcdn.com/d66ae37d46e00a1ecacfe9531986690a.jpg",
            ],
        });
    }
    if norm == "bacon" || norm.contains("runeterra") {
        return Some(&CuratedAsset {
            hero_url: "https://cmsassets.rgpub.io/sanity/images/dsfx7636/news/1a0c19d7924f8498e704f5c7e982b1d707f3f9a0-1920x1080.jpg",
            cover_url: "https://cmsassets.rgpub.io/sanity/images/dsfx7636/news/1a0c19d7924f8498e704f5c7e982b1d707f3f9a0-1920x1080.jpg",
            description: "Jeu de cartes stratégique dans l'univers de Runeterra mettant en scène champions, régions et synergies dynamiques.",
            developer: "Riot Games",
            publisher: "Riot Games",
            genres: &["Jeu de cartes", "Stratégie"],
            screenshots: &[],
        });
    }
    if norm == "lion" || norm.contains("2xko") {
        return Some(&CuratedAsset {
            hero_url: "https://cmsassets.rgpub.io/sanity/images/dsfx7636/news/a7a265f2268f45a3d74b76e3f08c4cc1d3f5ee5d-1920x1080.jpg",
            cover_url: "https://cmsassets.rgpub.io/sanity/images/dsfx7636/news/a7a265f2268f45a3d74b76e3f08c4cc1d3f5ee5d-1920x1080.jpg",
            description: "Jeu de combat en tag-team 2v2 avec les champions emblématiques de League of Legends.",
            developer: "Riot Games",
            publisher: "Riot Games",
            genres: &["Combat", "Action"],
            screenshots: &[],
        });
    }
    if norm == "prometheus" || norm.contains("overwatch") {
        return Some(&CuratedAsset {
            hero_url: "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2357570/library_hero.jpg",
            cover_url: "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2357570/library_600x900.jpg",
            description: "Hero shooter en équipe 5v5 se déroulant dans un futur optimiste avec plus de 40 héros dotés de capacités uniques.",
            developer: "Blizzard Entertainment",
            publisher: "Blizzard Entertainment",
            genres: &["Hero Shooter", "FPS", "Compétitif"],
            screenshots: &[
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2357570/library_hero.jpg",
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2357570/header.jpg",
            ],
        });
    }
    if norm == "auks" || norm.contains("call of duty") {
        return Some(&CuratedAsset {
            hero_url: "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1938090/library_hero.jpg",
            cover_url: "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1938090/library_600x900.jpg",
            description: "Expérience Call of Duty unifiée réunissant campagne, multijoueur compétitif, Zombies et Warzone.",
            developer: "Activision / Treyarch / Infinity Ward",
            publisher: "Activision",
            genres: &["FPS", "Action", "Multijoueur"],
            screenshots: &[
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1938090/library_hero.jpg",
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1938090/header.jpg",
            ],
        });
    }
    if norm == "fenris" || norm.contains("diablo iv") || norm.contains("diablo 4") {
        return Some(&CuratedAsset {
            hero_url: "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2344520/library_hero.jpg",
            cover_url: "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2344520/library_600x900.jpg",
            description: "Action-RPG sombre en monde ouvert à Sanctuaire face au retour de Lilith, Fille de la Haine.",
            developer: "Blizzard Entertainment",
            publisher: "Blizzard Entertainment",
            genres: &["Action-RPG", "Hack & Slash"],
            screenshots: &[
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2344520/library_hero.jpg",
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/2344520/header.jpg",
            ],
        });
    }
    if norm == "hs_beta" || norm.contains("hearthstone") {
        return Some(&CuratedAsset {
            hero_url: "https://bnetcmsus-a.akamaihd.net/cms/blog_header/o0/O0G0Q74X1M6A1584479264784.jpg",
            cover_url: "https://bnetcmsus-a.akamaihd.net/cms/blog_header/o0/O0G0Q74X1M6A1584479264784.jpg",
            description: "Jeu de cartes stratégique effréné et accessible dans l'univers légendaire de Warcraft.",
            developer: "Blizzard Entertainment",
            publisher: "Blizzard Entertainment",
            genres: &["Jeu de cartes", "Stratégie"],
            screenshots: &[],
        });
    }
    if norm == "wow" || norm.contains("world of warcraft") {
        return Some(&CuratedAsset {
            hero_url: "https://bnetcmsus-a.akamaihd.net/cms/blog_header/2g/2G409142M9P31724782461449.jpg",
            cover_url: "https://bnetcmsus-a.akamaihd.net/cms/blog_header/2g/2G409142M9P31724782461449.jpg",
            description: "MMORPG emblématique d'Azeroth à travers donjons, raids, exploration et affrontements PvP.",
            developer: "Blizzard Entertainment",
            publisher: "Blizzard Entertainment",
            genres: &["MMORPG", "Aventure", "RPG"],
            screenshots: &[],
        });
    }
    if norm == "s2" || norm.contains("starcraft") {
        return Some(&CuratedAsset {
            hero_url: "https://bnetcmsus-a.akamaihd.net/cms/blog_header/x4/X492694787531521057435197.jpg",
            cover_url: "https://bnetcmsus-a.akamaihd.net/cms/blog_header/x4/X492694787531521057435197.jpg",
            description: "Jeu de stratégie en temps réel culte opposant Terrans, Zergs et Protoss dans le secteur de Koprulu.",
            developer: "Blizzard Entertainment",
            publisher: "Blizzard Entertainment",
            genres: &["STR", "Compétitif"],
            screenshots: &[],
        });
    }
    if norm.contains("roblox") {
        return Some(&CuratedAsset {
            hero_url: "https://images.rbxcdn.com/d66ae37d46e00a1ecacfe9531986690a.jpg",
            cover_url: "https://images.rbxcdn.com/c83761712c58384892d63501cad3a1ee",
            description: "Plateforme mondiale de création et d'expériences multijoueurs générées par la communauté.",
            developer: "Roblox Corporation",
            publisher: "Roblox Corporation",
            genres: &["Sandbox", "Multijoueur", "Création"],
            screenshots: &[
                "https://images.rbxcdn.com/d66ae37d46e00a1ecacfe9531986690a.jpg",
            ],
        });
    }
    None
}

pub fn curated_external_artwork(id_or_appid: &str, name: &str) -> Option<(String, String)> {
    let asset = curated_asset_for_key(id_or_appid).or_else(|| curated_asset_for_key(name))?;
    Some((asset.hero_url.to_string(), asset.cover_url.to_string()))
}

/// Translations of curated descriptions, keyed by the French source text.
/// Order: (en, es, de, pl).
const CURATED_DESCRIPTION_I18N: &[(&str, [&str; 4])] = &[
    ("Jeu de tir tactique 5v5 basé sur les compétences d'agents, mêlant précision balistique et capacités uniques.", [
        "Tactical 5v5 shooter built around agent abilities, blending precise gunplay with unique skills.",
        "Shooter táctico 5v5 basado en las habilidades de los agentes, que combina precisión balística y poderes únicos.",
        "Taktischer 5v5-Shooter rund um Agentenfähigkeiten, der präzises Gunplay mit einzigartigen Skills verbindet.",
        "Taktyczna strzelanka 5v5 oparta na umiejętnościach agentów, łącząca precyzyjne strzelanie z unikalnymi zdolnościami.",
    ]),
    ("MOBA stratégique en 5 contre 5 avec plus de 160 champions aux mécaniques uniques dans la Faille de l'invocateur.", [
        "Strategic 5v5 MOBA with over 160 champions and unique mechanics on Summoner's Rift.",
        "MOBA estratégico 5 contra 5 con más de 160 campeones de mecánicas únicas en la Grieta del Invocador.",
        "Strategisches 5v5-MOBA mit über 160 Champions und einzigartigen Mechaniken auf der Kluft der Beschwörer.",
        "Strategiczna MOBA 5 na 5 z ponad 160 bohaterami o unikalnych mechanikach na Summoner's Rift.",
    ]),
    ("Jeu bac à sable emblématique d'exploration, construction et survie dans un monde infini en blocs.", [
        "Iconic sandbox game of exploration, building and survival in an infinite world of blocks.",
        "Icónico juego sandbox de exploración, construcción y supervivencia en un mundo infinito de bloques.",
        "Ikonisches Sandbox-Spiel über Erkundung, Bauen und Überleben in einer unendlichen Welt aus Blöcken.",
        "Kultowa gra sandboksowa o eksploracji, budowaniu i przetrwaniu w nieskończonym świecie z bloków.",
    ]),
    ("Jeu de cartes stratégique dans l'univers de Runeterra mettant en scène champions, régions et synergies dynamiques.", [
        "Strategic card game set in Runeterra featuring champions, regions and dynamic synergies.",
        "Juego de cartas estratégico en el universo de Runaterra con campeones, regiones y sinergias dinámicas.",
        "Strategisches Kartenspiel in Runeterra mit Champions, Regionen und dynamischen Synergien.",
        "Strategiczna gra karciana w świecie Runeterry z bohaterami, regionami i dynamicznymi synergiami.",
    ]),
    ("Jeu de combat en tag-team 2v2 avec les champions emblématiques de League of Legends.", [
        "2v2 tag-team fighting game starring iconic League of Legends champions.",
        "Juego de lucha por equipos 2v2 con los campeones icónicos de League of Legends.",
        "2v2-Tag-Team-Kampfspiel mit den ikonischen Champions aus League of Legends.",
        "Bijatyka drużynowa 2v2 z kultowymi bohaterami League of Legends.",
    ]),
    ("Hero shooter en équipe 5v5 se déroulant dans un futur optimiste avec plus de 40 héros dotés de capacités uniques.", [
        "Team-based 5v5 hero shooter set in an optimistic future with over 40 heroes and unique abilities.",
        "Hero shooter por equipos 5v5 ambientado en un futuro optimista con más de 40 héroes de habilidades únicas.",
        "Team-basierter 5v5-Hero-Shooter in einer optimistischen Zukunft mit über 40 Helden und einzigartigen Fähigkeiten.",
        "Drużynowa strzelanka 5v5 z bohaterami, osadzona w optymistycznej przyszłości, z ponad 40 postaciami o unikalnych zdolnościach.",
    ]),
    ("Expérience Call of Duty unifiée réunissant campagne, multijoueur compétitif, Zombies et Warzone.", [
        "Unified Call of Duty experience bringing together campaign, competitive multiplayer, Zombies and Warzone.",
        "Experiencia unificada de Call of Duty que reúne campaña, multijugador competitivo, Zombis y Warzone.",
        "Vereintes Call-of-Duty-Erlebnis mit Kampagne, kompetitivem Multiplayer, Zombies und Warzone.",
        "Zunifikowane Call of Duty łączące kampanię, rywalizacyjny tryb wieloosobowy, Zombie i Warzone.",
    ]),
    ("Action-RPG sombre en monde ouvert à Sanctuaire face au retour de Lilith, Fille de la Haine.", [
        "Dark open-world action RPG set in Sanctuary as Lilith, Daughter of Hatred, returns.",
        "RPG de acción oscuro de mundo abierto en Santuario ante el regreso de Lilith, Hija del Odio.",
        "Düsteres Open-World-Action-RPG in Sanktuario, in dem Lilith, die Tochter des Hasses, zurückkehrt.",
        "Mroczne RPG akcji z otwartym światem w Sanktuarium, do którego powraca Lilith, Córka Nienawiści.",
    ]),
    ("Jeu de cartes stratégique effréné et accessible dans l'univers légendaire de Warcraft.", [
        "Fast-paced, accessible strategy card game set in the legendary Warcraft universe.",
        "Juego de cartas estratégico, frenético y accesible en el legendario universo de Warcraft.",
        "Rasantes, zugängliches Strategie-Kartenspiel im legendären Warcraft-Universum.",
        "Dynamiczna i przystępna strategiczna gra karciana w legendarnym uniwersum Warcrafta.",
    ]),
    ("MMORPG emblématique d'Azeroth à travers donjons, raids, exploration et affrontements PvP.", [
        "Iconic MMORPG set in Azeroth with dungeons, raids, exploration and PvP battles.",
        "MMORPG icónico de Azeroth con mazmorras, bandas, exploración y combates JcJ.",
        "Ikonisches MMORPG in Azeroth mit Dungeons, Schlachtzügen, Erkundung und PvP-Kämpfen.",
        "Kultowe MMORPG w Azeroth z lochami, rajdami, eksploracją i walkami PvP.",
    ]),
    ("Jeu de stratégie en temps réel culte opposant Terrans, Zergs et Protoss dans le secteur de Koprulu.", [
        "Cult real-time strategy game pitting Terrans, Zerg and Protoss against each other in the Koprulu Sector.",
        "Juego de estrategia en tiempo real de culto que enfrenta a terran, zerg y protoss en el sector Koprulu.",
        "Kult-Echtzeitstrategiespiel, in dem Terraner, Zerg und Protoss im Koprulu-Sektor aufeinandertreffen.",
        "Kultowa strategia czasu rzeczywistego, w której Terranie, Zergowie i Protossi walczą w sektorze Koprulu.",
    ]),
];

/// Genre labels written in French in the curated table. Order: (en, es, de, pl).
const CURATED_GENRE_I18N: &[(&str, [&str; 4])] = &[
    ("FPS tactique", ["Tactical FPS", "FPS táctico", "Taktischer FPS", "Taktyczny FPS"]),
    ("Compétitif", ["Competitive", "Competitivo", "Kompetitiv", "Rywalizacja"]),
    ("Stratégie", ["Strategy", "Estrategia", "Strategie", "Strategia"]),
    ("Survie", ["Survival", "Supervivencia", "Survival", "Survival"]),
    ("Aventure", ["Adventure", "Aventura", "Abenteuer", "Przygodowa"]),
    ("Jeu de cartes", ["Card game", "Juego de cartas", "Kartenspiel", "Gra karciana"]),
    ("Combat", ["Fighting", "Lucha", "Kampfspiel", "Bijatyka"]),
    ("Multijoueur", ["Multiplayer", "Multijugador", "Mehrspieler", "Wieloosobowa"]),
    ("STR", ["RTS", "ETR", "Echtzeitstrategie", "RTS"]),
];

fn lang_slot(lang: &str) -> Option<usize> {
    match lang.trim().to_ascii_lowercase().as_str() {
        "en" => Some(0),
        "es" => Some(1),
        "de" => Some(2),
        "pl" => Some(3),
        _ => None, // French is the source language
    }
}

fn localize_curated(text: &str, table: &[(&str, [&str; 4])], lang: &str) -> String {
    let Some(slot) = lang_slot(lang) else {
        return text.to_string();
    };
    table
        .iter()
        .find(|(fr, _)| *fr == text)
        .map(|(_, tr)| tr[slot].to_string())
        .unwrap_or_else(|| text.to_string())
}

pub fn get_external_game_details(appid: &str, lang: &str) -> Option<GameDetails> {
    let asset = curated_asset_for_key(appid)?;
    let appid_lower = appid.trim().to_ascii_lowercase();
    let display_name = match appid_lower.as_str() {
        id if id.starts_with("minecraft") => "Minecraft",
        "valorant" => "VALORANT",
        "league_of_legends" => "League of Legends",
        "bacon" => "Legends of Runeterra",
        "lion" => "2XKO",
        "prometheus" => "Overwatch",
        "auks" => "Call of Duty",
        "fenris" => "Diablo IV",
        "wow" => "World of Warcraft",
        "hs_beta" => "Hearthstone",
        "s2" => "StarCraft II",
        "roblox" => "Roblox",
        other => other,
    };
    let mut shots: Vec<String> = asset.screenshots.iter().map(|s| s.to_string()).collect();
    if shots.is_empty() && !asset.hero_url.is_empty() {
        shots.push(asset.hero_url.to_string());
    }
    Some(GameDetails {
        appid: appid.to_string(),
        short_description: format!(
            "{display_name} — {}",
            localize_curated(asset.description, CURATED_DESCRIPTION_I18N, lang)
        ),
        developers: vec![asset.developer.to_string()],
        publishers: vec![asset.publisher.to_string()],
        release_date: String::new(),
        genres: asset
            .genres
            .iter()
            .map(|g| localize_curated(g, CURATED_GENRE_I18N, lang))
            .collect(),
        metacritic_score: None,
        screenshots: shots,
        header_image: asset.hero_url.to_string(),
    })
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn clean_exe_path(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_string();
    if s.starts_with('"') {
        if let Some(end_q) = s[1..].find('"') {
            s = s[1..1 + end_q].to_string();
        }
    }
    if let Some(idx) = s.rfind(',') {
        let after = s[idx + 1..].trim();
        if after.chars().all(|c| c.is_ascii_digit() || c == '-') && !after.is_empty() {
            s = s[..idx].trim().to_string();
        }
    }
    let clean = s.trim_matches('"').trim().to_string();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn dir_size_recursive(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let Ok(entries) = fs::read_dir(current) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                if let Ok(metadata) = entry.metadata() {
                    total = total.saturating_add(metadata.len());
                }
            }
        }
    }
    total
}

fn dir_size_quick(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut sum = 0u64;
    for e in entries.flatten().take(40) {
        if let Ok(meta) = e.metadata() {
            if meta.is_file() {
                sum = sum.saturating_add(meta.len());
            }
        }
    }
    sum
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn find_main_exe_in_dir(dir: &Path, preferred_hint: &str) -> Option<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    let hint_lower = preferred_hint.to_ascii_lowercase();
    let mut fallback: Option<String> = None;

    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let Some(ext) = p.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("exe") {
            continue;
        }
        let fname = e.file_name().to_string_lossy().to_ascii_lowercase();
        if fname.contains("unins")
            || fname.contains("crash")
            || fname.contains("redist")
            || fname.contains("setup")
            || fname.contains("cleanup")
            || fname.contains("launcher")
            || fname.contains("anticheat")
        {
            continue;
        }
        let full = p.to_string_lossy().to_string();
        if !hint_lower.is_empty() && fname.contains(&hint_lower.split_whitespace().next().unwrap_or("")) {
            return Some(full);
        }
        if fallback.is_none() {
            fallback = Some(full);
        }
    }
    fallback
}

/* -------------------------------------------------------------------------
   1. Riot Games (VALORANT, League of Legends, TFT, Legends of Runeterra, 2XKO)
   ------------------------------------------------------------------------- */

fn riot_product_display_name(product: &str) -> &'static str {
    match product {
        "valorant" => "VALORANT",
        "league_of_legends" => "League of Legends",
        "bacon" => "Legends of Runeterra",
        "lion" => "2XKO",
        _ => "Riot Game",
    }
}

pub fn parse_riot_installs_json(raw: &str) -> (Option<String>, Vec<(String, String, String)>) {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return (None, Vec::new());
    };
    let rc_exe = v
        .get("rc_live")
        .or_else(|| v.get("rc_default"))
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut installs = Vec::new();
    if let Some(map) = v.get("associated_client").and_then(|x| x.as_object()) {
        for (install_dir, client_exe) in map {
            let dir_norm = install_dir
                .to_ascii_lowercase()
                .replace('\\', "/");
            let dir_trimmed = dir_norm.trim_end_matches('/');
            let product = if dir_trimmed.contains("league of legends")
                || dir_trimmed.contains("league_of_legends")
            {
                "league_of_legends"
            } else if dir_trimmed.contains("runeterra") || dir_trimmed.contains("/bacon") {
                "bacon"
            } else if dir_trimmed.contains("2xko") || dir_trimmed.contains("/lion") {
                "lion"
            } else if dir_trimmed.contains("valorant") {
                "valorant"
            } else {
                continue;
            };
            let exe = client_exe
                .as_str()
                .map(|s| s.trim().to_string())
                .or_else(|| rc_exe.clone())
                .unwrap_or_default();
            installs.push((
                product.to_string(),
                install_dir.trim_end_matches(&['/', '\\'][..]).to_string(),
                exe,
            ));
        }
    }
    (rc_exe, installs)
}

fn scan_riot_games() -> Vec<Game> {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
    let riot_root = Path::new(&program_data).join("Riot Games");
    let installs_file = riot_root.join("RiotClientInstalls.json");

    let mut rc_exe: Option<String> = None;
    let mut products: Vec<(String, Option<String>, String)> = Vec::new();
    let mut seen_products: HashSet<String> = HashSet::new();

    if let Ok(raw) = fs::read_to_string(&installs_file) {
        let (default_rc, parsed) = parse_riot_installs_json(&raw);
        rc_exe = default_rc;
        for (product, dir, exe) in parsed {
            if seen_products.insert(product.clone()) {
                let dir_opt = if Path::new(&dir).exists() {
                    Some(dir)
                } else {
                    None
                };
                if dir_opt.is_some() {
                    products.push((product, dir_opt, exe));
                }
            }
        }
    }

    // Fallback 1: inspect Metadata/*/*.product_settings.yaml for installed Riot titles
    let meta_dir = riot_root.join("Metadata");
    if let Ok(entries) = fs::read_dir(&meta_dir) {
        for entry in entries.flatten() {
            let folder = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let product = folder.split('.').next().unwrap_or("");
            if product == "teamfighttactics" {
                continue;
            }
            if !matches!(product, "valorant" | "league_of_legends" | "bacon" | "lion") {
                continue;
            }
            if seen_products.contains(product) {
                continue;
            }
            let settings_yaml = entry.path().join(format!("{folder}.product_settings.yaml"));
            if let Ok(yaml) = fs::read_to_string(&settings_yaml) {
                let install_dir = yaml.lines().find_map(|line| {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("product_install_full_path:") {
                        let clean = rest
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .replace('/', "\\");
                        if !clean.is_empty() && Path::new(&clean).exists() {
                            return Some(clean);
                        }
                    }
                    None
                });
                if let Some(dir) = install_dir {
                    seen_products.insert(product.to_string());
                    products.push((
                        product.to_string(),
                        Some(dir),
                        rc_exe.clone().unwrap_or_default(),
                    ));
                }
            }
        }
    }

    // Fallback 2 (Windows): scan Uninstall Registry for "Riot Game *" keys (HKCU + HKLM)
    #[cfg(target_os = "windows")]
    {
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let root = RegKey::predef(hive);
            for uninstall_path in [
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            ] {
                let Ok(ukey) = root.open_subkey(uninstall_path) else {
                    continue;
                };
                for sub_name in ukey.enum_keys().flatten() {
                    let lower = sub_name.to_ascii_lowercase();
                    if !lower.starts_with("riot game ") {
                        continue;
                    }
                    let Ok(sub) = ukey.open_subkey(&sub_name) else {
                        continue;
                    };
                    let product = if lower.contains("valorant") {
                        "valorant"
                    } else if lower.contains("league_of_legends") || lower.contains("league of legends") {
                        "league_of_legends"
                    } else if lower.contains("bacon") || lower.contains("runeterra") {
                        "bacon"
                    } else if lower.contains("lion") || lower.contains("2xko") {
                        "lion"
                    } else {
                        continue;
                    };
                    if seen_products.contains(product) {
                        continue;
                    }
                    let loc = sub
                        .get_value::<String, _>("InstallLocation")
                        .ok()
                        .map(|s| s.trim().trim_matches('"').replace('/', "\\"))
                        .filter(|s| !s.is_empty() && Path::new(s).exists());
                    if let Some(dir) = loc {
                        if rc_exe.is_none() {
                            if let Ok(uninst) = sub.get_value::<String, _>("UninstallString") {
                                if let Some(exe) = clean_exe_path(&uninst) {
                                    if Path::new(&exe).exists() {
                                        rc_exe = Some(exe);
                                    }
                                }
                            }
                        }
                        seen_products.insert(product.to_string());
                        products.push((
                            product.to_string(),
                            Some(dir),
                            rc_exe.clone().unwrap_or_default(),
                        ));
                    }
                }
            }
        }

        // Fallback 3: probe standard Riot Games drive directories + RiotClientServices.exe
        for drive in ["C:", "D:", "E:", "F:"] {
            let base = PathBuf::from(format!(r"{drive}\Riot Games"));
            if !base.exists() {
                continue;
            }
            if rc_exe.is_none() {
                let rc_cand = base.join("Riot Client").join("RiotClientServices.exe");
                if rc_cand.exists() {
                    rc_exe = Some(rc_cand.to_string_lossy().to_string());
                }
            }
            for (product, rels) in [
                ("valorant", &[r"VALORANT\live", "VALORANT"][..]),
                ("league_of_legends", &["League of Legends"][..]),
                ("bacon", &["LoR"][..]),
                ("lion", &["2XKO"][..]),
            ] {
                if seen_products.contains(product) {
                    continue;
                }
                for rel in rels {
                    let cand = base.join(rel);
                    if cand.exists() {
                        seen_products.insert(product.to_string());
                        products.push((
                            product.to_string(),
                            Some(cand.to_string_lossy().to_string()),
                            rc_exe.clone().unwrap_or_default(),
                        ));
                        break;
                    }
                }
            }
        }
    }

    products
        .into_iter()
        .map(|(product, install_dir, exe)| {
            let name = riot_product_display_name(&product).to_string();
            let (hero_url, cover_url) = curated_external_artwork(&product, &name).unwrap_or_default();
            let size_on_disk = install_dir
                .as_deref()
                .map(|d| dir_size_quick(Path::new(d)))
                .unwrap_or(0);
            Game {
                id: format!("riot_{product}"),
                appid: Some(product),
                name,
                source: "riot".to_string(),
                size_on_disk,
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path: if exe.is_empty() { rc_exe.clone() } else { Some(exe) },
                install_dir,
                hero_url,
                logo_url: String::new(),
                cover_url: cover_url.clone(),
                icon_url: cover_url,
                is_favorite: false,
                tag: "Riot".to_string(),
            }
        })
        .collect()
}

/* -------------------------------------------------------------------------
   2. Battle.net (Overwatch, Call of Duty, Diablo IV, WoW, Hearthstone, SC2)
   ------------------------------------------------------------------------- */

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn extract_battlenet_uid(uninstall_str: &str) -> Option<String> {
    let marker = "--uid=";
    let idx = uninstall_str.find(marker)?;
    let rest = &uninstall_str[idx + marker.len()..];
    let uid: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '"')
        .collect();
    let clean = uid.trim().to_ascii_lowercase();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

pub fn battlenet_launch_code(uid: &str) -> String {
    match uid.trim().to_ascii_lowercase().as_str() {
        "prometheus" => "Pro".to_string(),
        "auks" => "AUKS".to_string(),
        "fenris" => "Fen".to_string(),
        "wow" => "WoW".to_string(),
        "wow_classic" => "WoWC".to_string(),
        "hs_beta" => "WTCG".to_string(),
        "hero" => "Hero".to_string(),
        "s2" => "S2".to_string(),
        "s1" => "S1".to_string(),
        "diablo3" => "D3".to_string(),
        "osi" => "OSI".to_string(),
        "odin" => "ODIN".to_string(),
        "lazr" => "LAZR".to_string(),
        "fore" => "FORE".to_string(),
        "wlby" => "WLBY".to_string(),
        "viper" => "VIPR".to_string(),
        "rtro" => "RTRO".to_string(),
        "w3" => "W3".to_string(),
        "zeus" => "ZEUS".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

#[cfg(target_os = "windows")]
fn find_battlenet_client_exe() -> Option<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for base in [
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Battle.net",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Battle.net",
    ] {
        if let Ok(key) = hklm.open_subkey(base) {
            if let Ok(icon) = key.get_value::<String, _>("DisplayIcon") {
                if let Some(clean) = clean_exe_path(&icon) {
                    if Path::new(&clean).exists() {
                        return Some(clean);
                    }
                }
            }
            if let Ok(loc) = key.get_value::<String, _>("InstallLocation") {
                let candidate = Path::new(loc.trim()).join("Battle.net.exe");
                if candidate.exists() {
                    return Some(candidate.to_string_lossy().to_string());
                }
            }
        }
    }
    let default_exe = Path::new(r"C:\Program Files (x86)\Battle.net\Battle.net.exe");
    if default_exe.exists() {
        return Some(default_exe.to_string_lossy().to_string());
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn find_battlenet_client_exe() -> Option<String> {
    None
}

#[cfg(target_os = "windows")]
fn scan_battlenet_games() -> Vec<Game> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let h = RegKey::predef(hive);
        for root_path in [
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Ok(root) = h.open_subkey(root_path) else {
                continue;
            };
            for name_res in root.enum_keys() {
                let Ok(sub_name) = name_res else {
                    continue;
                };
                let Ok(sub) = root.open_subkey(&sub_name) else {
                    continue;
                };
                let Ok(uninstall) = sub.get_value::<String, _>("UninstallString") else {
                    continue;
                };
                if !uninstall.to_ascii_lowercase().contains("blizzard uninstaller") {
                    continue;
                }
                let Some(uid) = extract_battlenet_uid(&uninstall) else {
                    continue;
                };
                if uid == "battle.net" || uid == "bna" || seen.contains(&uid) {
                    continue;
                }

                let display_name = sub
                    .get_value::<String, _>("DisplayName")
                    .unwrap_or_else(|_| sub_name.clone());
                let icon_exe = sub
                    .get_value::<String, _>("DisplayIcon")
                    .ok()
                    .and_then(|s| clean_exe_path(&s))
                    .filter(|p| Path::new(p).exists());

                let install_dir = sub
                    .get_value::<String, _>("InstallLocation")
                    .ok()
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .filter(|s| !s.is_empty() && Path::new(s).exists())
                    .or_else(|| {
                        icon_exe
                            .as_deref()
                            .and_then(|p| Path::new(p).parent())
                            .map(|p| p.to_string_lossy().to_string())
                            .filter(|s| !s.is_empty() && Path::new(s).exists())
                    });
                if install_dir.is_none() {
                    continue;
                }

                let exe_path = icon_exe.or_else(|| {
                    install_dir
                        .as_deref()
                        .and_then(|d| find_main_exe_in_dir(Path::new(d), &display_name))
                });

                seen.insert(uid.clone());
                let (hero_url, cover_url) =
                    curated_external_artwork(&uid, &display_name).unwrap_or_default();
                let size_on_disk = install_dir
                    .as_deref()
                    .map(|d| dir_size_quick(Path::new(d)))
                    .unwrap_or(0);

                out.push(Game {
                    id: format!("bnet_{uid}"),
                    appid: Some(uid),
                    name: display_name,
                    source: "battlenet".to_string(),
                    size_on_disk,
                    last_played: 0,
                    playtime_minutes: 0,
                    playtime_2weeks_minutes: 0,
                    exe_path,
                    install_dir,
                    hero_url,
                    logo_url: String::new(),
                    cover_url: cover_url.clone(),
                    icon_url: cover_url,
                    is_favorite: false,
                    tag: "Battle.net".to_string(),
                });
            }
        }
    }

    out
}

#[cfg(not(target_os = "windows"))]
fn scan_battlenet_games() -> Vec<Game> {
    Vec::new()
}

/* -------------------------------------------------------------------------
   3. Ubisoft Connect
   ------------------------------------------------------------------------- */

#[cfg(target_os = "windows")]
fn scan_ubisoft_games() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for reg_path in [
        r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
        r"SOFTWARE\Ubisoft\Launcher\Installs",
    ] {
        let Ok(installs) = hklm.open_subkey(reg_path) else {
            continue;
        };

        for id_res in installs.enum_keys() {
            let Ok(uid) = id_res else {
                continue;
            };
            if !seen.insert(uid.clone()) {
                continue;
            }
            let Ok(sub) = installs.open_subkey(&uid) else {
                continue;
            };
            let Ok(dir) = sub.get_value::<String, _>("InstallDir") else {
                continue;
            };
            let clean_dir = dir.trim().trim_end_matches(&['/', '\\'][..]).to_string();
            if clean_dir.is_empty() || !Path::new(&clean_dir).exists() {
                continue;
            }

            let name = [
                format!(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Uplay Install {uid}"),
                format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Uplay Install {uid}"),
            ]
            .iter()
            .find_map(|p| {
                hklm.open_subkey(p)
                    .ok()
                    .and_then(|k| k.get_value::<String, _>("DisplayName").ok())
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or_else(|| {
                Path::new(&clean_dir)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| format!("Ubisoft {uid}"))
            });

            let exe_path = find_main_exe_in_dir(Path::new(&clean_dir), &name);
            out.push(Game {
                id: format!("ubisoft_{uid}"),
                appid: Some(uid),
                name,
                source: "ubisoft".to_string(),
                size_on_disk: dir_size_quick(Path::new(&clean_dir)),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path,
                install_dir: Some(clean_dir),
                hero_url: String::new(),
                logo_url: String::new(),
                cover_url: String::new(),
                icon_url: String::new(),
                is_favorite: false,
                tag: "Ubisoft".to_string(),
            });
        }
    }

    out
}

#[cfg(not(target_os = "windows"))]
fn scan_ubisoft_games() -> Vec<Game> {
    Vec::new()
}

/* -------------------------------------------------------------------------
   4. GOG Galaxy
   ------------------------------------------------------------------------- */

#[cfg(target_os = "windows")]
fn scan_gog_games() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for reg_path in [
        r"SOFTWARE\WOW6432Node\GOG.com\Games",
        r"SOFTWARE\GOG.com\Games",
    ] {
        let Ok(games_key) = hklm.open_subkey(reg_path) else {
            continue;
        };

        for gid_res in games_key.enum_keys() {
            let Ok(gid) = gid_res else {
                continue;
            };
            if !seen.insert(gid.clone()) {
                continue;
            }
            let Ok(sub) = games_key.open_subkey(&gid) else {
                continue;
            };
            let Ok(name) = sub.get_value::<String, _>("gameName") else {
                continue;
            };
            let dir = sub
                .get_value::<String, _>("path")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && Path::new(s).exists());
            let Some(install_dir) = dir else {
                continue;
            };
            let exe_path = sub
                .get_value::<String, _>("exe")
                .ok()
                .and_then(|s| clean_exe_path(&s))
                .filter(|p| Path::new(p).exists())
                .or_else(|| find_main_exe_in_dir(Path::new(&install_dir), &name));

            out.push(Game {
                id: format!("gog_{gid}"),
                appid: Some(gid),
                name,
                source: "gog".to_string(),
                size_on_disk: dir_size_quick(Path::new(&install_dir)),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path,
                install_dir: Some(install_dir),
                hero_url: String::new(),
                logo_url: String::new(),
                cover_url: String::new(),
                icon_url: String::new(),
                is_favorite: false,
                tag: "GOG".to_string(),
            });
        }
    }

    out
}

#[cfg(target_os = "linux")]
fn scan_gog_games() -> Vec<Game> {
    crate::heroic_local::scan_heroic_gog_games()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn scan_gog_games() -> Vec<Game> {
    Vec::new()
}

/* -------------------------------------------------------------------------
   5. EA App
   ------------------------------------------------------------------------- */

#[cfg(target_os = "windows")]
fn scan_ea_games() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = Vec::new();
    let mut seen_dirs: HashSet<String> = HashSet::new();

    for base in [r"SOFTWARE\WOW6432Node\EA Games", r"SOFTWARE\EA Games"] {
        let Ok(ea_root) = hklm.open_subkey(base) else {
            continue;
        };
        for key_res in ea_root.enum_keys() {
            let Ok(title) = key_res else {
                continue;
            };
            let lower = title.to_ascii_lowercase();
            if lower.contains("ea app")
                || lower.contains("ea desktop")
                || lower.contains("origin")
                || lower.contains("anticheat")
                || lower.contains("javelin")
            {
                continue;
            }
            let Ok(sub) = ea_root.open_subkey(&title) else {
                continue;
            };
            let Ok(dir) = sub.get_value::<String, _>("Install Dir") else {
                continue;
            };
            let clean_dir = dir.trim().trim_end_matches(&['/', '\\'][..]).to_string();
            if clean_dir.is_empty() || !Path::new(&clean_dir).exists() {
                continue;
            }
            let norm_dir = clean_dir.to_ascii_lowercase();
            if !seen_dirs.insert(norm_dir) {
                continue;
            }
            let display_name = sub
                .get_value::<String, _>("DisplayName")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| title.clone());
            let exe_path = find_main_exe_in_dir(Path::new(&clean_dir), &display_name);
            let slug = slugify(&display_name);
            out.push(Game {
                id: format!("ea_{slug}"),
                appid: Some(slug),
                name: display_name,
                source: "ea".to_string(),
                size_on_disk: dir_size_quick(Path::new(&clean_dir)),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path,
                install_dir: Some(clean_dir),
                hero_url: String::new(),
                logo_url: String::new(),
                cover_url: String::new(),
                icon_url: String::new(),
                is_favorite: false,
                tag: "EA".to_string(),
            });
        }
    }

    out
}

#[cfg(not(target_os = "windows"))]
fn scan_ea_games() -> Vec<Game> {
    Vec::new()
}

/* -------------------------------------------------------------------------
   Rockstar Games Launcher (HKLM\SOFTWARE\WOW6432Node\Rockstar Games\<title>)
   ------------------------------------------------------------------------- */

/// Rockstar's launcher folder, from its own registry key.
#[cfg(target_os = "windows")]
fn find_rockstar_launcher_exe() -> Option<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    [r"SOFTWARE\WOW6432Node\Rockstar Games\Launcher", r"SOFTWARE\Rockstar Games\Launcher"]
        .iter()
        .filter_map(|k| hklm.open_subkey(k).ok())
        .filter_map(|k| k.get_value::<String, _>("InstallFolder").ok())
        .map(|dir| Path::new(dir.trim()).join("Launcher.exe"))
        .find(|p| p.is_file())
}

/// Steam store id of Rockstar titles: their art (Steam CDN) and store page
/// (description, screenshots) come from there.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn rockstar_steam_appid(title: &str) -> Option<&'static str> {
    let t = title.to_ascii_lowercase();
    Some(if t.contains("grand theft auto v") || t == "gtav" {
        "271590"
    } else if t.contains("red dead redemption 2") {
        "1174180"
    } else if t.contains("red dead redemption") {
        "2668510"
    } else if t.contains("l.a. noire") || t.contains("la noire") {
        "110800"
    } else if t.contains("max payne 3") {
        "204100"
    } else if t.contains("grand theft auto iv") {
        "12210"
    } else if t.contains("bully") {
        "12200"
    } else {
        return None;
    })
}

/// The real game binary for well-known titles (their folders also hold
/// stubs, BattlEye loaders and language pickers).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn rockstar_game_exe(dir: &Path, title: &str) -> Option<String> {
    let t = title.to_ascii_lowercase();
    let known: &[&str] = if t.contains("grand theft auto v") || t == "gtav" {
        &["GTA5_Enhanced.exe", "GTA5.exe", "PlayGTAV.exe"]
    } else if t.contains("red dead redemption 2") {
        &["RDR2.exe"]
    } else if t.contains("red dead redemption") {
        &["RDR.exe"]
    } else if t.contains("l.a. noire") || t.contains("la noire") {
        &["LANoire.exe"]
    } else if t.contains("max payne 3") {
        &["MaxPayne3.exe"]
    } else if t.contains("bully") {
        &["Bully.exe"]
    } else {
        &[]
    };
    known
        .iter()
        .map(|exe| dir.join(exe))
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
        .or_else(|| find_main_exe_in_dir(dir, title))
}

#[cfg(target_os = "windows")]
fn scan_rockstar_games() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = Vec::new();
    let mut seen_dirs: HashSet<String> = HashSet::new();

    for base in [r"SOFTWARE\WOW6432Node\Rockstar Games", r"SOFTWARE\Rockstar Games"] {
        let Ok(root) = hklm.open_subkey(base) else {
            continue;
        };
        for title in root.enum_keys().flatten() {
            let lower = title.to_ascii_lowercase();
            if lower == "launcher" || lower.contains("social club") || lower.contains("launcher") {
                continue;
            }
            let Ok(sub) = root.open_subkey(&title) else {
                continue;
            };
            let Ok(dir) = sub.get_value::<String, _>("InstallFolder") else {
                continue;
            };
            let clean_dir = dir.trim().trim_end_matches(&['/', '\\'][..]).to_string();
            let norm = clean_dir.to_ascii_lowercase();
            // Steam / Epic copies also leave a key here; those stores list them already.
            if clean_dir.is_empty()
                || norm.contains("steamapps")
                || norm.contains("epic games")
                || !Path::new(&clean_dir).is_dir()
                || !seen_dirs.insert(norm)
            {
                continue;
            }
            let slug = slugify(&title);
            let steam_id = rockstar_steam_appid(&title);
            let cdn = |file: &str| {
                steam_id
                    .map(|id| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/{file}"))
                    .unwrap_or_default()
            };
            out.push(Game {
                id: format!("rockstar_{slug}"),
                // The Steam id makes the game sheet load the store page.
                appid: Some(steam_id.map(str::to_string).unwrap_or(slug)),
                exe_path: rockstar_game_exe(Path::new(&clean_dir), &title),
                name: title,
                source: "rockstar".to_string(),
                size_on_disk: dir_size_quick(Path::new(&clean_dir)),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                install_dir: Some(clean_dir),
                hero_url: cdn("library_hero.jpg"),
                logo_url: cdn("logo.png"),
                cover_url: cdn("library_600x900.jpg"),
                icon_url: cdn("capsule_231x87.jpg"),
                is_favorite: false,
                tag: "Rockstar".to_string(),
            });
        }
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn scan_rockstar_games() -> Vec<Game> {
    Vec::new()
}

/* -------------------------------------------------------------------------
   RecompLauncher (PC recomps: Zelda 64: Recompiled, …). Its library.json in
   <data dir>/com.recomplauncher.app lists each installed game's folder and
   program. Windows, macOS and Linux (incl. Flatpak).
   ------------------------------------------------------------------------- */

/// RecompLauncher data folders: the standard one, then the Flatpak one.
fn recomp_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("com.recomplauncher.app"));
    }
    if let Some(home) = crate::platform::home_dir() {
        #[cfg(target_os = "macos")]
        dirs.push(home.join("Library/Application Support/com.recomplauncher.app"));
        #[cfg(target_os = "linux")]
        {
            let data = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"));
            dirs.push(data.join("com.recomplauncher.app"));
            dirs.push(home.join(".var/app/com.recomplauncher.RecompLauncher/data/com.recomplauncher.app"));
        }
        let _ = &home;
    }
    if let Some(exe) = find_recomp_launcher() {
        // Portable mode keeps its data beside the launcher.
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("data"));
        }
    }
    dirs.into_iter().filter(|d| d.join("library.json").is_file()).collect()
}

/// The launcher itself, to start games through it (`--play <id>`) so its play
/// time, save backups and quick menu keep working.
fn find_recomp_launcher() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let mut candidates = Vec::new();
        for (hive, key) in [
            (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        ] {
            let Ok(root) = RegKey::predef(hive).open_subkey(key) else {
                continue;
            };
            for name in root.enum_keys().flatten() {
                let Ok(sub) = root.open_subkey(&name) else { continue };
                let display: String = sub.get_value("DisplayName").unwrap_or_default();
                if !display.to_ascii_lowercase().contains("recomplauncher") {
                    continue;
                }
                if let Ok(icon) = sub.get_value::<String, _>("DisplayIcon") {
                    candidates.push(PathBuf::from(icon.split(',').next().unwrap_or("").trim_matches('"')));
                }
                if let Ok(dir) = sub.get_value::<String, _>("InstallLocation") {
                    let dir = PathBuf::from(dir.trim_matches('"'));
                    candidates.push(dir.join("recomplauncher.exe"));
                    candidates.push(dir.join("RecompLauncher.exe"));
                }
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let dir = PathBuf::from(local).join("RecompLauncher");
            candidates.push(dir.join("recomplauncher.exe"));
            candidates.push(dir.join("RecompLauncher.exe"));
        }
        candidates.into_iter().find(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        let apps = [PathBuf::from("/Applications/RecompLauncher.app")]
            .into_iter()
            .chain(crate::platform::home_dir().map(|h| h.join("Applications/RecompLauncher.app")));
        for app in apps {
            let Ok(entries) = fs::read_dir(app.join("Contents/MacOS")) else { continue };
            if let Some(bin) = entries.flatten().map(|e| e.path()).find(|p| p.is_file()) {
                return Some(bin);
            }
        }
        None
    }
    #[cfg(target_os = "linux")]
    {
        ["recomplauncher", "recomp-launcher", "RecompLauncher"]
            .iter()
            .find_map(|b| crate::platform::which(b))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    None
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct RecompLibrary {
    installed: std::collections::BTreeMap<String, RecompInstalled>,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct RecompInstalled {
    id: String,
    name: String,
    game: String,
    path: PathBuf,
    exe: Option<PathBuf>,
    size: u64,
    played_secs: u64,
    last_played: u64,
    cover_file: Option<PathBuf>,
    hero_file: Option<PathBuf>,
    logo_file: Option<PathBuf>,
    icon_file: Option<PathBuf>,
}

/// Games listed in one library.json (`data_dir` resolves the player's own pictures).
fn parse_recomp_library(raw: &str, data_dir: &Path) -> Vec<Game> {
    let Ok(lib) = serde_json::from_str::<RecompLibrary>(raw) else {
        return Vec::new();
    };
    let picture = |p: &Option<PathBuf>| -> String {
        p.as_ref()
            .map(|p| if p.is_absolute() { p.clone() } else { data_dir.join(p) })
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    lib.installed
        .into_iter()
        .filter(|(_, g)| g.path.is_dir())
        .map(|(key, g)| {
            let id = if g.id.is_empty() { key } else { g.id.clone() };
            // "Show Game Names": the original game's name when the launcher knows it.
            let name = if !g.game.trim().is_empty() { g.game.clone() } else { g.name.clone() };
            Game {
                id: format!("recomp_{id}"),
                appid: Some(id),
                name,
                source: "recomp".to_string(),
                size_on_disk: g.size,
                last_played: g.last_played,
                playtime_minutes: g.played_secs / 60,
                playtime_2weeks_minutes: 0,
                exe_path: g.exe.as_ref().map(|e| g.path.join(e).to_string_lossy().to_string()),
                install_dir: Some(g.path.to_string_lossy().to_string()),
                hero_url: picture(&g.hero_file),
                logo_url: picture(&g.logo_file),
                cover_url: picture(&g.cover_file),
                icon_url: picture(&g.icon_file),
                is_favorite: false,
                tag: "Recomp".to_string(),
            }
        })
        .collect()
}

fn scan_recomp_games() -> Vec<Game> {
    let mut seen = HashSet::new();
    recomp_data_dirs()
        .into_iter()
        .flat_map(|dir| {
            fs::read_to_string(dir.join("library.json"))
                .map(|raw| parse_recomp_library(&raw, &dir))
                .unwrap_or_default()
        })
        .filter(|g| seen.insert(g.id.clone()))
        .collect()
}

/// Through RecompLauncher when it is installed, else the game's own program.
fn launch_recomp_game(appid: &str, exe_path: Option<&str>, extra: &[&str]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let flatpak = !Path::new("/.flatpak-info").exists()
        && crate::platform::which("flatpak").is_some()
        && crate::platform::home_dir()
            .map(|h| h.join(".var/app/com.recomplauncher.RecompLauncher").is_dir())
            .unwrap_or(false);
    #[cfg(not(target_os = "linux"))]
    let flatpak = false;

    let mut cmd = if let Some(launcher) = find_recomp_launcher() {
        let mut c = Command::new(launcher);
        c.args(["--play", appid]);
        c
    } else if flatpak {
        let mut c = Command::new("flatpak");
        c.args(["run", "com.recomplauncher.RecompLauncher", "--play", appid]);
        c
    } else {
        let exe = exe_path
            .filter(|p| Path::new(p).is_file())
            .ok_or_else(|| "RecompLauncher et le jeu introuvables".to_string())?;
        let mut c = Command::new(exe);
        if let Some(dir) = Path::new(exe).parent() {
            c.current_dir(dir);
        }
        c
    };
    cmd.args(extra)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Impossible de lancer le recomp: {e}"))
}

/* -------------------------------------------------------------------------
   6. Xbox / Microsoft Store (C..F:\XboxGames\*\Content\MicrosoftGame.Config)
   ------------------------------------------------------------------------- */

/* -------------------------------------------------------------------------
   Rockstar Games Launcher (HKLM\SOFTWARE\WOW6432Node\Rockstar Games\<title>)
   ------------------------------------------------------------------------- */

/// Rockstar's launcher folder, from its own registry key.
#[cfg(target_os = "windows")]
fn find_rockstar_launcher_exe() -> Option<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    [r"SOFTWARE\WOW6432Node\Rockstar Games\Launcher", r"SOFTWARE\Rockstar Games\Launcher"]
        .iter()
        .filter_map(|k| hklm.open_subkey(k).ok())
        .filter_map(|k| k.get_value::<String, _>("InstallFolder").ok())
        .map(|dir| Path::new(dir.trim()).join("Launcher.exe"))
        .find(|p| p.is_file())
}

/// Steam store id of Rockstar titles: their art (Steam CDN) and store page
/// (description, screenshots) come from there.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn rockstar_steam_appid(title: &str) -> Option<&'static str> {
    let t = title.to_ascii_lowercase();
    Some(if t.contains("grand theft auto v") || t == "gtav" {
        "271590"
    } else if t.contains("red dead redemption 2") {
        "1174180"
    } else if t.contains("red dead redemption") {
        "2668510"
    } else if t.contains("l.a. noire") || t.contains("la noire") {
        "110800"
    } else if t.contains("max payne 3") {
        "204100"
    } else if t.contains("grand theft auto iv") {
        "12210"
    } else if t.contains("bully") {
        "12200"
    } else {
        return None;
    })
}

/// The real game binary for well-known titles (their folders also hold
/// stubs, BattlEye loaders and language pickers).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn rockstar_game_exe(dir: &Path, title: &str) -> Option<String> {
    let t = title.to_ascii_lowercase();
    let known: &[&str] = if t.contains("grand theft auto v") || t == "gtav" {
        &["GTA5_Enhanced.exe", "GTA5.exe", "PlayGTAV.exe"]
    } else if t.contains("red dead redemption 2") {
        &["RDR2.exe"]
    } else if t.contains("red dead redemption") {
        &["RDR.exe"]
    } else if t.contains("l.a. noire") || t.contains("la noire") {
        &["LANoire.exe"]
    } else if t.contains("max payne 3") {
        &["MaxPayne3.exe"]
    } else if t.contains("bully") {
        &["Bully.exe"]
    } else {
        &[]
    };
    known
        .iter()
        .map(|exe| dir.join(exe))
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
        .or_else(|| find_main_exe_in_dir(dir, title))
}

#[cfg(target_os = "windows")]
fn scan_rockstar_games() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out = Vec::new();
    let mut seen_dirs: HashSet<String> = HashSet::new();

    for base in [r"SOFTWARE\WOW6432Node\Rockstar Games", r"SOFTWARE\Rockstar Games"] {
        let Ok(root) = hklm.open_subkey(base) else {
            continue;
        };
        for title in root.enum_keys().flatten() {
            let lower = title.to_ascii_lowercase();
            if lower == "launcher" || lower.contains("social club") || lower.contains("launcher") {
                continue;
            }
            let Ok(sub) = root.open_subkey(&title) else {
                continue;
            };
            let Ok(dir) = sub.get_value::<String, _>("InstallFolder") else {
                continue;
            };
            let clean_dir = dir.trim().trim_end_matches(&['/', '\\'][..]).to_string();
            let norm = clean_dir.to_ascii_lowercase();
            // Steam / Epic copies also leave a key here; those stores list them already.
            if clean_dir.is_empty()
                || norm.contains("steamapps")
                || norm.contains("epic games")
                || !Path::new(&clean_dir).is_dir()
                || !seen_dirs.insert(norm)
            {
                continue;
            }
            let slug = slugify(&title);
            let steam_id = rockstar_steam_appid(&title);
            let cdn = |file: &str| {
                steam_id
                    .map(|id| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/{file}"))
                    .unwrap_or_default()
            };
            out.push(Game {
                id: format!("rockstar_{slug}"),
                // The Steam id makes the game sheet load the store page.
                appid: Some(steam_id.map(str::to_string).unwrap_or(slug)),
                exe_path: rockstar_game_exe(Path::new(&clean_dir), &title),
                name: title,
                source: "rockstar".to_string(),
                size_on_disk: dir_size_quick(Path::new(&clean_dir)),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                install_dir: Some(clean_dir),
                hero_url: cdn("library_hero.jpg"),
                logo_url: cdn("logo.png"),
                cover_url: cdn("library_600x900.jpg"),
                icon_url: cdn("capsule_231x87.jpg"),
                is_favorite: false,
                tag: "Rockstar".to_string(),
            });
        }
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn scan_rockstar_games() -> Vec<Game> {
    Vec::new()
}

/* -------------------------------------------------------------------------
   RecompLauncher (PC recomps: Zelda 64: Recompiled, …). Its library.json in
   <data dir>/com.recomplauncher.app lists each installed game's folder and
   program. Windows, macOS and Linux (incl. Flatpak).
   ------------------------------------------------------------------------- */

/// RecompLauncher data folders: the standard one, then the Flatpak one.
fn recomp_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("com.recomplauncher.app"));
    }
    if let Some(home) = crate::platform::home_dir() {
        #[cfg(target_os = "macos")]
        dirs.push(home.join("Library/Application Support/com.recomplauncher.app"));
        #[cfg(target_os = "linux")]
        {
            let data = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"));
            dirs.push(data.join("com.recomplauncher.app"));
            dirs.push(home.join(".var/app/com.recomplauncher.RecompLauncher/data/com.recomplauncher.app"));
        }
        let _ = &home;
    }
    if let Some(exe) = find_recomp_launcher() {
        // Portable mode keeps its data beside the launcher.
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("data"));
        }
    }
    dirs.into_iter().filter(|d| d.join("library.json").is_file()).collect()
}

/// The launcher itself, to start games through it (`--play <id>`) so its play
/// time, save backups and quick menu keep working.
fn find_recomp_launcher() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let mut candidates = Vec::new();
        for (hive, key) in [
            (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        ] {
            let Ok(root) = RegKey::predef(hive).open_subkey(key) else {
                continue;
            };
            for name in root.enum_keys().flatten() {
                let Ok(sub) = root.open_subkey(&name) else { continue };
                let display: String = sub.get_value("DisplayName").unwrap_or_default();
                if !display.to_ascii_lowercase().contains("recomplauncher") {
                    continue;
                }
                if let Ok(icon) = sub.get_value::<String, _>("DisplayIcon") {
                    candidates.push(PathBuf::from(icon.split(',').next().unwrap_or("").trim_matches('"')));
                }
                if let Ok(dir) = sub.get_value::<String, _>("InstallLocation") {
                    let dir = PathBuf::from(dir.trim_matches('"'));
                    candidates.push(dir.join("recomplauncher.exe"));
                    candidates.push(dir.join("RecompLauncher.exe"));
                }
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let dir = PathBuf::from(local).join("RecompLauncher");
            candidates.push(dir.join("recomplauncher.exe"));
            candidates.push(dir.join("RecompLauncher.exe"));
        }
        candidates.into_iter().find(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        let apps = [PathBuf::from("/Applications/RecompLauncher.app")]
            .into_iter()
            .chain(crate::platform::home_dir().map(|h| h.join("Applications/RecompLauncher.app")));
        for app in apps {
            let Ok(entries) = fs::read_dir(app.join("Contents/MacOS")) else { continue };
            if let Some(bin) = entries.flatten().map(|e| e.path()).find(|p| p.is_file()) {
                return Some(bin);
            }
        }
        None
    }
    #[cfg(target_os = "linux")]
    {
        ["recomplauncher", "recomp-launcher", "RecompLauncher"]
            .iter()
            .find_map(|b| crate::platform::which(b))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    None
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct RecompLibrary {
    installed: std::collections::BTreeMap<String, RecompInstalled>,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct RecompInstalled {
    id: String,
    name: String,
    game: String,
    path: PathBuf,
    exe: Option<PathBuf>,
    size: u64,
    played_secs: u64,
    last_played: u64,
    cover_file: Option<PathBuf>,
    hero_file: Option<PathBuf>,
    logo_file: Option<PathBuf>,
    icon_file: Option<PathBuf>,
}

/// Games listed in one library.json (`data_dir` resolves the player's own pictures).
fn parse_recomp_library(raw: &str, data_dir: &Path) -> Vec<Game> {
    let Ok(lib) = serde_json::from_str::<RecompLibrary>(raw) else {
        return Vec::new();
    };
    let picture = |p: &Option<PathBuf>| -> String {
        p.as_ref()
            .map(|p| if p.is_absolute() { p.clone() } else { data_dir.join(p) })
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    lib.installed
        .into_iter()
        .filter(|(_, g)| g.path.is_dir())
        .map(|(key, g)| {
            let id = if g.id.is_empty() { key } else { g.id.clone() };
            // "Show Game Names": the original game's name when the launcher knows it.
            let name = if !g.game.trim().is_empty() { g.game.clone() } else { g.name.clone() };
            Game {
                id: format!("recomp_{id}"),
                appid: Some(id),
                name,
                source: "recomp".to_string(),
                size_on_disk: g.size,
                last_played: g.last_played,
                playtime_minutes: g.played_secs / 60,
                playtime_2weeks_minutes: 0,
                exe_path: g.exe.as_ref().map(|e| g.path.join(e).to_string_lossy().to_string()),
                install_dir: Some(g.path.to_string_lossy().to_string()),
                hero_url: picture(&g.hero_file),
                logo_url: picture(&g.logo_file),
                cover_url: picture(&g.cover_file),
                icon_url: picture(&g.icon_file),
                is_favorite: false,
                tag: "Recomp".to_string(),
            }
        })
        .collect()
}

fn scan_recomp_games() -> Vec<Game> {
    let mut seen = HashSet::new();
    recomp_data_dirs()
        .into_iter()
        .flat_map(|dir| {
            fs::read_to_string(dir.join("library.json"))
                .map(|raw| parse_recomp_library(&raw, &dir))
                .unwrap_or_default()
        })
        .filter(|g| seen.insert(g.id.clone()))
        .collect()
}

/// Through RecompLauncher when it is installed, else the game's own program.
fn launch_recomp_game(appid: &str, exe_path: Option<&str>, extra: &[&str]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let flatpak = !Path::new("/.flatpak-info").exists()
        && crate::platform::which("flatpak").is_some()
        && crate::platform::home_dir()
            .map(|h| h.join(".var/app/com.recomplauncher.RecompLauncher").is_dir())
            .unwrap_or(false);
    #[cfg(not(target_os = "linux"))]
    let flatpak = false;

    let mut cmd = if let Some(launcher) = find_recomp_launcher() {
        let mut c = Command::new(launcher);
        c.args(["--play", appid]);
        c
    } else if flatpak {
        let mut c = Command::new("flatpak");
        c.args(["run", "com.recomplauncher.RecompLauncher", "--play", appid]);
        c
    } else {
        let exe = exe_path
            .filter(|p| Path::new(p).is_file())
            .ok_or_else(|| "RecompLauncher et le jeu introuvables".to_string())?;
        let mut c = Command::new(exe);
        if let Some(dir) = Path::new(exe).parent() {
            c.current_dir(dir);
        }
        c
    };
    cmd.args(extra)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Impossible de lancer le recomp: {e}"))
}


fn extract_xml_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!(r#"{attr}=""#);
    let idx = tag.find(&needle)?;
    let rest = &tag[idx + needle.len()..];
    let end = rest.find('"')?;
    let val = rest[..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

pub struct XboxConfigInfo {
    pub name: String,
    pub exe: Option<String>,
    pub splash: Option<String>,
    pub logo: Option<String>,
}

pub fn parse_xbox_game_config(xml: &str) -> Option<XboxConfigInfo> {
    let mut name: Option<String> = None;
    let mut exe: Option<String> = None;
    let mut splash: Option<String> = None;
    let mut logo: Option<String> = None;

    for part in xml.split('<') {
        if part.starts_with("ShellVisuals") || part.starts_with("Identity") {
            if name.is_none() {
                if let Some(n) = extract_xml_attr(part, "DefaultDisplayName") {
                    if !n.starts_with("ms-resource:") {
                        name = Some(n);
                    }
                }
            }
            if splash.is_none() {
                splash = extract_xml_attr(part, "SplashScreenImage");
            }
            if logo.is_none() {
                logo = extract_xml_attr(part, "Square480x480Logo")
                    .or_else(|| extract_xml_attr(part, "StoreLogo"))
                    .or_else(|| extract_xml_attr(part, "Square150x150Logo"));
            }
        }
        if exe.is_none() && part.starts_with("Executable ") {
            if let Some(e) = extract_xml_attr(part, "Name") {
                exe = Some(e);
            }
        }
    }

    name.map(|n| XboxConfigInfo {
        name: n,
        exe,
        splash,
        logo,
    })
}

fn extract_xml_tag_text(xml: &str, tag_name: &str) -> Option<String> {
    let open = format!("<{tag_name}>");
    let close = format!("</{tag_name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let val = xml[start..end].trim();
    if val.is_empty() || val.starts_with("ms-resource:") {
        None
    } else {
        Some(val.to_string())
    }
}

fn parse_appx_manifest(xml: &str) -> Option<XboxConfigInfo> {
    let name = extract_xml_tag_text(xml, "DisplayName")?;
    let mut exe: Option<String> = None;
    let mut logo: Option<String> = None;
    for part in xml.split('<') {
        if exe.is_none() && (part.starts_with("Application ") || part.starts_with("uap:Application ")) {
            if let Some(e) = extract_xml_attr(part, "Executable") {
                exe = Some(e);
            }
        }
        if logo.is_none() && (part.starts_with("uap:VisualElements") || part.starts_with("VisualElements")) {
            logo = extract_xml_attr(part, "Square150x150Logo")
                .or_else(|| extract_xml_attr(part, "Square44x44Logo"));
        }
    }
    Some(XboxConfigInfo {
        name,
        exe,
        splash: None,
        logo,
    })
}

fn read_gaming_root_dir(drive: char) -> Option<PathBuf> {
    let marker = PathBuf::from(format!(r"{drive}:\.GamingRoot"));
    let bytes = fs::read(&marker).ok()?;
    // .GamingRoot starts with "RGBX" + 4-byte version/flags + UTF-16LE relative folder path
    if bytes.len() <= 8 || &bytes[0..4] != b"RGBX" {
        return None;
    }
    let u16s: Vec<u16> = bytes[8..]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&w| w != 0)
        .collect();
    let rel = String::from_utf16(&u16s).ok()?.trim().trim_start_matches('\\').to_string();
    if rel.is_empty() {
        return None;
    }
    let full = PathBuf::from(format!(r"{drive}:\{rel}"));
    if full.exists() {
        Some(full)
    } else {
        None
    }
}

fn collect_xbox_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();

    for drive in 'C'..='Z' {
        if let Some(custom) = read_gaming_root_dir(drive) {
            let key = custom.to_string_lossy().to_ascii_lowercase();
            if seen.insert(key) {
                roots.push(custom);
            }
        }
        let std_root = PathBuf::from(format!(r"{drive}:\XboxGames"));
        if std_root.exists() {
            let key = std_root.to_string_lossy().to_ascii_lowercase();
            if seen.insert(key) {
                roots.push(std_root);
            }
        }
    }

    let modifiable = PathBuf::from(r"C:\Program Files\ModifiableWindowsApps");
    if modifiable.exists() {
        let key = modifiable.to_string_lossy().to_ascii_lowercase();
        if seen.insert(key) {
            roots.push(modifiable);
        }
    }

    roots
}

fn scan_xbox_games() -> Vec<Game> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for root in collect_xbox_roots() {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let game_dir = entry.path();
            if !game_dir.is_dir() {
                continue;
            }
            let content_dir = if game_dir.join("Content").is_dir() {
                game_dir.join("Content")
            } else {
                game_dir.clone()
            };

            let parsed = fs::read_to_string(content_dir.join("MicrosoftGame.Config"))
                .ok()
                .and_then(|xml| parse_xbox_game_config(&xml))
                .or_else(|| {
                    fs::read_to_string(content_dir.join("AppxManifest.xml"))
                        .ok()
                        .and_then(|xml| parse_appx_manifest(&xml))
                });

            let has_manifest = content_dir.join("MicrosoftGame.Config").exists()
                || content_dir.join("AppxManifest.xml").exists();
            if !has_manifest && parsed.is_none() {
                continue;
            }

            let folder_name = entry.file_name().to_string_lossy().to_string();
            let name = parsed
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| folder_name.clone());
            if name.to_ascii_lowercase().contains("launcher") {
                continue;
            }
            let slug = slugify(&name);
            if slug.is_empty() || !seen.insert(slug.clone()) {
                continue;
            }

            let rel_exe = parsed.as_ref().and_then(|c| c.exe.clone());
            let exe_path = rel_exe
                .map(|r| content_dir.join(r))
                .filter(|p| p.exists())
                .map(|p| p.to_string_lossy().to_string())
                .or_else(|| find_main_exe_in_dir(&content_dir, &name));

            let local_splash = parsed
                .as_ref()
                .and_then(|c| c.splash.as_deref())
                .map(|r| content_dir.join(r))
                .filter(|p| p.exists())
                .map(|p| p.to_string_lossy().to_string());
            let local_logo = parsed
                .as_ref()
                .and_then(|c| c.logo.as_deref())
                .map(|r| content_dir.join(r))
                .filter(|p| p.exists())
                .map(|p| p.to_string_lossy().to_string());

            let (curated_hero, curated_cover) =
                curated_external_artwork(&slug, &name).unwrap_or_default();
            let hero_url = local_splash.unwrap_or(curated_hero);
            let cover_url = if !curated_cover.is_empty() {
                curated_cover
            } else {
                local_logo.unwrap_or_default()
            };

            out.push(Game {
                id: format!("xbox_{slug}"),
                appid: Some(slug),
                name,
                source: "xbox".to_string(),
                size_on_disk: dir_size_quick(&content_dir),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path,
                install_dir: Some(game_dir.to_string_lossy().to_string()),
                hero_url,
                logo_url: String::new(),
                cover_url: cover_url.clone(),
                icon_url: cover_url,
                is_favorite: false,
                tag: "Xbox".to_string(),
            });
        }
    }

    out
}

/* -------------------------------------------------------------------------
   7. Roblox (Windows Official/UWP/Bloxstrap/Fishstrap, macOS .app, Linux Sober)
   ------------------------------------------------------------------------- */

#[cfg(target_os = "windows")]
fn find_latest_roblox_version_exe(versions_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let entries = fs::read_dir(versions_dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf, PathBuf)> = None;

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !fname.starts_with("version-") {
            continue;
        }
        let exe = [dir.join("RobloxPlayerBeta.exe"), dir.join("RobloxPlayerLauncher.exe")]
            .into_iter()
            .find(|p| p.is_file());
        let Some(exe_path) = exe else {
            continue;
        };
        let modified = fs::metadata(&exe_path)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if best.as_ref().map(|(t, _, _)| modified > *t).unwrap_or(true) {
            best = Some((modified, exe_path, dir));
        }
    }

    best.map(|(_, exe, dir)| (exe, dir))
}

#[cfg(target_os = "windows")]
fn find_roblox_uwp_package() -> Option<(String, Option<PathBuf>)> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let repo_path = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    if let Ok(repo) = hkcu.open_subkey(repo_path) {
        for key_name in repo.enum_keys().flatten() {
            if !key_name.to_ascii_uppercase().starts_with("ROBLOXCORPORATION.ROBLOX_") {
                continue;
            }
            // Package full name: ROBLOXCORPORATION.ROBLOX_<ver>_<arch>__<publisherId>
            let pfn = key_name
                .rsplit("__")
                .next()
                .filter(|pub_id| !pub_id.is_empty() && *pub_id != key_name)
                .map(|pub_id| format!("ROBLOXCORPORATION.ROBLOX_{pub_id}"))
                .unwrap_or_else(|| "ROBLOXCORPORATION.ROBLOX_55nm5eh3cm0pr".to_string());
            let root_dir = repo
                .open_subkey(&key_name)
                .ok()
                .and_then(|sub| sub.get_value::<String, _>("PackageRootFolder").ok())
                .map(PathBuf::from)
                .filter(|p| p.exists());
            return Some((format!("uwp:{pfn}!App"), root_dir));
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn find_windows_roblox_install() -> Option<(String, Option<PathBuf>, String)> {
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 1. Bloxstrap / Fishstrap (preferred when user explicitly installed a bootstrapper)
    for (strap_name, exe_name, reg_subkey) in [
        ("Bloxstrap", "Bloxstrap.exe", r"SOFTWARE\Bloxstrap"),
        ("Fishstrap", "Fishstrap.exe", r"SOFTWARE\Fishstrap"),
    ] {
        if let Ok(key) = hkcu.open_subkey(reg_subkey) {
            if let Ok(loc) = key.get_value::<String, _>("InstallLocation") {
                let dir = PathBuf::from(loc.trim());
                let exe = dir.join(exe_name);
                if exe.is_file() {
                    return Some((exe.to_string_lossy().to_string(), Some(dir), strap_name.to_string()));
                }
            }
        }
        if let Some(ref lad) = local_app_data {
            let dir = lad.join(strap_name);
            let exe = dir.join(exe_name);
            if exe.is_file() {
                return Some((exe.to_string_lossy().to_string(), Some(dir), strap_name.to_string()));
            }
        }
    }

    // 2. Official Roblox desktop client (%LOCALAPPDATA%\Roblox\Versions & Program Files)
    let mut version_roots: Vec<PathBuf> = Vec::new();
    if let Some(ref lad) = local_app_data {
        version_roots.push(lad.join("Roblox").join("Versions"));
    }
    version_roots.push(PathBuf::from(r"C:\Program Files (x86)\Roblox\Versions"));
    version_roots.push(PathBuf::from(r"C:\Program Files\Roblox\Versions"));

    for vroot in version_roots {
        if let Some((exe, dir)) = find_latest_roblox_version_exe(&vroot) {
            return Some((exe.to_string_lossy().to_string(), Some(dir), "Roblox".to_string()));
        }
    }

    // Fallback: Uninstall registry key for official roblox-player
    if let Ok(sub) = hkcu.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\roblox-player") {
        if let Ok(icon) = sub.get_value::<String, _>("DisplayIcon") {
            if let Some(exe) = clean_exe_path(&icon) {
                if Path::new(&exe).is_file() {
                    let dir = Path::new(&exe).parent().map(Path::to_path_buf);
                    return Some((exe, dir, "Roblox".to_string()));
                }
            }
        }
    }

    // 3. Microsoft Store UWP package
    if let Some((uwp_uri, root_dir)) = find_roblox_uwp_package() {
        return Some((uwp_uri, root_dir, "Microsoft Store".to_string()));
    }

    None
}

#[cfg(target_os = "windows")]
fn scan_roblox_games() -> Vec<Game> {
    let Some((exe, install_dir, variant)) = find_windows_roblox_install() else {
        return Vec::new();
    };
    let (hero_url, cover_url) = curated_external_artwork("roblox", "Roblox").unwrap_or_default();
    let size_on_disk = install_dir
        .as_deref()
        .map(dir_size_quick)
        .unwrap_or(0);
    let tag = if variant == "Roblox" {
        "Roblox".to_string()
    } else {
        format!("Roblox ({variant})")
    };

    vec![Game {
        id: "roblox_player".to_string(),
        appid: Some("roblox".to_string()),
        name: "Roblox".to_string(),
        source: "roblox".to_string(),
        size_on_disk,
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: Some(exe),
        install_dir: install_dir.map(|p| p.to_string_lossy().to_string()),
        hero_url,
        logo_url: String::new(),
        cover_url: cover_url.clone(),
        icon_url: cover_url,
        is_favorite: false,
        tag,
    }]
}

#[cfg(target_os = "macos")]
fn find_macos_roblox_app() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("/Applications/Roblox.app")];
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join("Applications").join("Roblox.app"));
    }
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(target_os = "macos")]
fn scan_roblox_games() -> Vec<Game> {
    let Some(app_path) = find_macos_roblox_app() else {
        return Vec::new();
    };
    let (hero_url, cover_url) = curated_external_artwork("roblox", "Roblox").unwrap_or_default();
    let size_on_disk = dir_size_quick(&app_path);
    let path_str = app_path.to_string_lossy().to_string();

    vec![Game {
        id: "roblox_player".to_string(),
        appid: Some("roblox".to_string()),
        name: "Roblox".to_string(),
        source: "roblox".to_string(),
        size_on_disk,
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: Some(path_str.clone()),
        install_dir: Some(path_str),
        hero_url,
        logo_url: String::new(),
        cover_url: cover_url.clone(),
        icon_url: cover_url,
        is_favorite: false,
        tag: "Roblox".to_string(),
    }]
}

#[cfg(target_os = "linux")]
fn find_linux_sober_dir() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from("/var/lib/flatpak/app/org.vinegarhq.Sober"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications/org.vinegarhq.Sober.desktop"),
    ];
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join(".local/share/flatpak/app/org.vinegarhq.Sober"));
        candidates.push(home.join(".local/share/flatpak/exports/share/applications/org.vinegarhq.Sober.desktop"));
        candidates.push(home.join(".var/app/org.vinegarhq.Sober"));
    }
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(target_os = "linux")]
fn scan_roblox_games() -> Vec<Game> {
    let Some(sober_path) = find_linux_sober_dir() else {
        return Vec::new();
    };
    let (hero_url, cover_url) = curated_external_artwork("roblox", "Roblox").unwrap_or_default();
    let install_dir = if sober_path.is_dir() {
        Some(sober_path.to_string_lossy().to_string())
    } else {
        sober_path.parent().map(|p| p.to_string_lossy().to_string())
    };
    let size_on_disk = if sober_path.is_dir() {
        dir_size_quick(&sober_path)
    } else {
        0
    };

    vec![Game {
        id: "roblox_player".to_string(),
        appid: Some("roblox".to_string()),
        name: "Roblox".to_string(),
        source: "roblox".to_string(),
        size_on_disk,
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: Some("flatpak:org.vinegarhq.Sober".to_string()),
        install_dir,
        hero_url,
        logo_url: String::new(),
        cover_url: cover_url.clone(),
        icon_url: cover_url,
        is_favorite: false,
        tag: "Roblox (Sober)".to_string(),
    }]
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn scan_roblox_games() -> Vec<Game> {
    Vec::new()
}



/* -------------------------------------------------------------------------
   Prism Launcher / MultiMC-compatible instances
   ------------------------------------------------------------------------- */

fn parse_prism_instance_name(raw: &str, fallback: &str) -> String {
    raw.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if key.trim().eq_ignore_ascii_case("name") {
                let value = value.trim().trim_matches('"').trim();
                (!value.is_empty()).then(|| value.to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| fallback.to_string())
}

fn parse_prism_instance_stats(raw: &str) -> (u64, u64, u64) {
    let mut total_seconds = 0u64;
    let mut last_launch_ms = 0u64;
    let mut last_session_seconds = 0u64;

    for line in raw.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let parsed = value.trim().parse::<i64>().ok().filter(|value| *value > 0).unwrap_or(0) as u64;
        match key.trim() {
            "totalTimePlayed" => total_seconds = parsed,
            "lastLaunchTime" => last_launch_ms = parsed,
            "lastTimePlayed" => last_session_seconds = parsed,
            _ => {}
        }
    }

    (total_seconds, last_launch_ms / 1000, last_session_seconds)
}

fn prism_instances_dir_for_root(root: PathBuf) -> PathBuf {
    let config = root.join("prismlauncher.cfg");
    let configured = fs::read_to_string(config).ok().and_then(|raw| {
        raw.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            if !key.trim().eq_ignore_ascii_case("InstanceDir") {
                return None;
            }
            let value = value.trim().trim_matches('"').trim();
            if value.is_empty() {
                return None;
            }
            let path = PathBuf::from(value);
            Some(if path.is_absolute() { path } else { root.join(path) })
        })
    });
    configured.unwrap_or_else(|| root.join("instances"))
}

fn prism_instances_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(prism_instances_dir_for_root(PathBuf::from(appdata).join("PrismLauncher")));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = crate::platform::home_dir() {
        dirs.push(prism_instances_dir_for_root(
            home.join("Library/Application Support/PrismLauncher"),
        ));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data_home) = crate::platform::xdg_data_home() {
            dirs.push(prism_instances_dir_for_root(data_home.join("PrismLauncher")));
        }
        if let Some(home) = crate::platform::home_dir() {
            dirs.push(prism_instances_dir_for_root(
                home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"),
            ));
        }
    }

    let mut seen = HashSet::new();
    dirs.retain(|dir| seen.insert(canonical_instance_key(dir)));
    dirs
}


fn atlauncher_instances_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(custom) = std::env::var_os("ATLAUNCHER_DIR") {
        dirs.push(PathBuf::from(custom).join("instances"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(&appdata).join("ATLauncher/instances"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("ATLauncher/instances"));
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = crate::platform::home_dir() {
        dirs.push(home.join("Library/Application Support/ATLauncher/instances"));
        dirs.push(home.join("ATLauncher/instances"));
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = crate::platform::home_dir() {
        dirs.push(home.join(".local/share/ATLauncher/instances"));
        dirs.push(home.join(".atlauncher/instances"));
        dirs.push(home.join("ATLauncher/instances"));
    }
    dirs
}

fn atlauncher_instance_name(raw: &str, fallback: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return fallback.to_string();
    };
    value
        .get("launcher")
        .and_then(|launcher| launcher.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn canonical_instance_key(path: &Path) -> String {
    let normalized = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let value = normalized.to_string_lossy().to_string();
    if cfg!(target_os = "windows") {
        value.to_ascii_lowercase()
    } else {
        value
    }
}

fn scan_atlauncher_games() -> Vec<Game> {
    let mut games = Vec::new();
    let mut seen_paths = HashSet::new();
    let (hero_url, cover_url) =
        curated_external_artwork("minecraft", "Minecraft").unwrap_or_default();

    for instances_dir in atlauncher_instances_dirs() {
        let Ok(entries) = fs::read_dir(&instances_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let instance_dir = entry.path();
            if !instance_dir.is_dir() || !instance_dir.join("instance.json").is_file() {
                continue;
            }
            let path_key = canonical_instance_key(&instance_dir);
            if !seen_paths.insert(path_key) {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().trim().to_string();
            if folder_name.is_empty() {
                continue;
            }
            let metadata = fs::read_to_string(instance_dir.join("instance.json"))
                .unwrap_or_default();
            let name = atlauncher_instance_name(&metadata, &folder_name);
            let path = instance_dir.to_string_lossy().to_string();
            games.push(Game {
                id: format!("atlauncher_{folder_name}"),
                appid: Some(folder_name),
                name,
                source: "atlauncher".to_string(),
                size_on_disk: dir_size_quick(&instance_dir),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path: None,
                install_dir: Some(path),
                hero_url: hero_url.clone(),
                logo_url: String::new(),
                cover_url: cover_url.clone(),
                icon_url: cover_url.clone(),
                is_favorite: false,
                tag: "ATLauncher".to_string(),
            });
        }
    }
    games
}

fn multimc_instances_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("MultiMC/instances"));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = crate::platform::home_dir() {
        dirs.push(home.join("Library/Application Support/MultiMC/instances"));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data_home) = crate::platform::xdg_data_home() {
            dirs.push(data_home.join("multimc/instances"));
            dirs.push(data_home.join("MultiMC/instances"));
        }
        if let Some(home) = crate::platform::home_dir() {
            dirs.push(home.join(".local/share/multimc/instances"));
            dirs.push(home.join(".local/share/MultiMC/instances"));
        }
    }
    dirs
}

fn scan_multimc_games() -> Vec<Game> {
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    let (hero_url, cover_url) =
        curated_external_artwork("minecraft", "Minecraft").unwrap_or_default();

    for instances_dir in multimc_instances_dirs() {
        let Ok(entries) = fs::read_dir(&instances_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let instance_dir = entry.path();
            if !instance_dir.is_dir() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().trim().to_string();
            if folder_name.is_empty() || !seen.insert(folder_name.to_ascii_lowercase()) {
                continue;
            }
            if !instance_dir.join("mmc-pack.json").is_file()
                && !instance_dir.join("instance.cfg").is_file()
            {
                continue;
            }
            let cfg = fs::read_to_string(instance_dir.join("instance.cfg")).unwrap_or_default();
            let name = parse_prism_instance_name(&cfg, &folder_name);
            let path = instance_dir.to_string_lossy().to_string();
            games.push(Game {
                id: format!("multimc_{folder_name}"),
                appid: Some(folder_name),
                name,
                source: "multimc".to_string(),
                size_on_disk: dir_size_quick(&instance_dir),
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path: None,
                install_dir: Some(path),
                hero_url: hero_url.clone(),
                logo_url: String::new(),
                cover_url: cover_url.clone(),
                icon_url: cover_url.clone(),
                is_favorite: false,
                tag: "MultiMC".to_string(),
            });
        }
    }
    games
}

fn scan_prism_games() -> Vec<Game> {
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    let (hero_url, cover_url) =
        curated_external_artwork("minecraft", "Minecraft").unwrap_or_default();

    for instances_dir in prism_instances_dirs() {
        let Ok(entries) = fs::read_dir(&instances_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let instance_dir = entry.path();
            if !instance_dir.is_dir() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().trim().to_string();
            if folder_name.is_empty() || !seen.insert(folder_name.to_ascii_lowercase()) {
                continue;
            }
            // Prism and MultiMC store instance metadata in instance.cfg.
            if !instance_dir.join("mmc-pack.json").is_file()
                && !instance_dir.join("instance.cfg").is_file()
            {
                continue;
            }
            let cfg = fs::read_to_string(instance_dir.join("instance.cfg")).unwrap_or_default();
            let name = parse_prism_instance_name(&cfg, &folder_name);
            let (total_seconds, last_launch, _last_session_seconds) = parse_prism_instance_stats(&cfg);
            let id = format!("prism_{folder_name}");
            let path = instance_dir.to_string_lossy().to_string();
            games.push(Game {
                id,
                appid: Some(folder_name),
                name,
                source: "prism".to_string(),
                size_on_disk: dir_size_recursive(&instance_dir),
                last_played: last_launch,
                playtime_minutes: total_seconds / 60,
                playtime_2weeks_minutes: 0,
                exe_path: None,
                install_dir: Some(path),
                hero_url: hero_url.clone(),
                logo_url: String::new(),
                cover_url: cover_url.clone(),
                icon_url: cover_url.clone(),
                is_favorite: false,
                tag: "Prism Launcher".to_string(),
            });
        }
    }
    games
}

/* -------------------------------------------------------------------------
   7. Roblox (Windows Official/UWP/Bloxstrap/Fishstrap, macOS .app, Linux Sober)
   ------------------------------------------------------------------------- */

#[cfg(target_os = "windows")]
fn find_latest_roblox_version_exe(versions_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let entries = fs::read_dir(versions_dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf, PathBuf)> = None;

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !fname.starts_with("version-") {
            continue;
        }
        let exe = [dir.join("RobloxPlayerBeta.exe"), dir.join("RobloxPlayerLauncher.exe")]
            .into_iter()
            .find(|p| p.is_file());
        let Some(exe_path) = exe else {
            continue;
        };
        let modified = fs::metadata(&exe_path)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if best.as_ref().map(|(t, _, _)| modified > *t).unwrap_or(true) {
            best = Some((modified, exe_path, dir));
        }
    }

    best.map(|(_, exe, dir)| (exe, dir))
}

#[cfg(target_os = "windows")]
fn find_roblox_uwp_package() -> Option<(String, Option<PathBuf>)> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let repo_path = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    if let Ok(repo) = hkcu.open_subkey(repo_path) {
        for key_name in repo.enum_keys().flatten() {
            if !key_name.to_ascii_uppercase().starts_with("ROBLOXCORPORATION.ROBLOX_") {
                continue;
            }
            // Package full name: ROBLOXCORPORATION.ROBLOX_<ver>_<arch>__<publisherId>
            let pfn = key_name
                .rsplit("__")
                .next()
                .filter(|pub_id| !pub_id.is_empty() && *pub_id != key_name)
                .map(|pub_id| format!("ROBLOXCORPORATION.ROBLOX_{pub_id}"))
                .unwrap_or_else(|| "ROBLOXCORPORATION.ROBLOX_55nm5eh3cm0pr".to_string());
            let root_dir = repo
                .open_subkey(&key_name)
                .ok()
                .and_then(|sub| sub.get_value::<String, _>("PackageRootFolder").ok())
                .map(PathBuf::from)
                .filter(|p| p.exists());
            return Some((format!("uwp:{pfn}!App"), root_dir));
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn find_windows_roblox_install() -> Option<(String, Option<PathBuf>, String)> {
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 1. Bloxstrap / Fishstrap (preferred when user explicitly installed a bootstrapper)
    for (strap_name, exe_name, reg_subkey) in [
        ("Bloxstrap", "Bloxstrap.exe", r"SOFTWARE\Bloxstrap"),
        ("Fishstrap", "Fishstrap.exe", r"SOFTWARE\Fishstrap"),
    ] {
        if let Ok(key) = hkcu.open_subkey(reg_subkey) {
            if let Ok(loc) = key.get_value::<String, _>("InstallLocation") {
                let dir = PathBuf::from(loc.trim());
                let exe = dir.join(exe_name);
                if exe.is_file() {
                    return Some((exe.to_string_lossy().to_string(), Some(dir), strap_name.to_string()));
                }
            }
        }
        if let Some(ref lad) = local_app_data {
            let dir = lad.join(strap_name);
            let exe = dir.join(exe_name);
            if exe.is_file() {
                return Some((exe.to_string_lossy().to_string(), Some(dir), strap_name.to_string()));
            }
        }
    }

    // 2. Official Roblox desktop client (%LOCALAPPDATA%\Roblox\Versions & Program Files)
    let mut version_roots: Vec<PathBuf> = Vec::new();
    if let Some(ref lad) = local_app_data {
        version_roots.push(lad.join("Roblox").join("Versions"));
    }
    version_roots.push(PathBuf::from(r"C:\Program Files (x86)\Roblox\Versions"));
    version_roots.push(PathBuf::from(r"C:\Program Files\Roblox\Versions"));

    for vroot in version_roots {
        if let Some((exe, dir)) = find_latest_roblox_version_exe(&vroot) {
            return Some((exe.to_string_lossy().to_string(), Some(dir), "Roblox".to_string()));
        }
    }

    // Fallback: Uninstall registry key for official roblox-player
    if let Ok(sub) = hkcu.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\roblox-player") {
        if let Ok(icon) = sub.get_value::<String, _>("DisplayIcon") {
            if let Some(exe) = clean_exe_path(&icon) {
                if Path::new(&exe).is_file() {
                    let dir = Path::new(&exe).parent().map(Path::to_path_buf);
                    return Some((exe, dir, "Roblox".to_string()));
                }
            }
        }
    }

    // 3. Microsoft Store UWP package
    if let Some((uwp_uri, root_dir)) = find_roblox_uwp_package() {
        return Some((uwp_uri, root_dir, "Microsoft Store".to_string()));
    }

    None
}

#[cfg(target_os = "windows")]
fn scan_roblox_games() -> Vec<Game> {
    let Some((exe, install_dir, variant)) = find_windows_roblox_install() else {
        return Vec::new();
    };
    let (hero_url, cover_url) = curated_external_artwork("roblox", "Roblox").unwrap_or_default();
    let size_on_disk = install_dir
        .as_deref()
        .map(dir_size_quick)
        .unwrap_or(0);
    let tag = if variant == "Roblox" {
        "Roblox".to_string()
    } else {
        format!("Roblox ({variant})")
    };

    vec![Game {
        id: "roblox_player".to_string(),
        appid: Some("roblox".to_string()),
        name: "Roblox".to_string(),
        source: "roblox".to_string(),
        size_on_disk,
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: Some(exe),
        install_dir: install_dir.map(|p| p.to_string_lossy().to_string()),
        hero_url,
        logo_url: String::new(),
        cover_url: cover_url.clone(),
        icon_url: cover_url,
        is_favorite: false,
        tag,
    }]
}

#[cfg(target_os = "macos")]
fn find_macos_roblox_app() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("/Applications/Roblox.app")];
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join("Applications").join("Roblox.app"));
    }
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(target_os = "macos")]
fn scan_roblox_games() -> Vec<Game> {
    let Some(app_path) = find_macos_roblox_app() else {
        return Vec::new();
    };
    let (hero_url, cover_url) = curated_external_artwork("roblox", "Roblox").unwrap_or_default();
    let size_on_disk = dir_size_quick(&app_path);
    let path_str = app_path.to_string_lossy().to_string();

    vec![Game {
        id: "roblox_player".to_string(),
        appid: Some("roblox".to_string()),
        name: "Roblox".to_string(),
        source: "roblox".to_string(),
        size_on_disk,
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: Some(path_str.clone()),
        install_dir: Some(path_str),
        hero_url,
        logo_url: String::new(),
        cover_url: cover_url.clone(),
        icon_url: cover_url,
        is_favorite: false,
        tag: "Roblox".to_string(),
    }]
}

#[cfg(target_os = "linux")]
fn find_linux_sober_dir() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from("/var/lib/flatpak/app/org.vinegarhq.Sober"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications/org.vinegarhq.Sober.desktop"),
    ];
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join(".local/share/flatpak/app/org.vinegarhq.Sober"));
        candidates.push(home.join(".local/share/flatpak/exports/share/applications/org.vinegarhq.Sober.desktop"));
        candidates.push(home.join(".var/app/org.vinegarhq.Sober"));
    }
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(target_os = "linux")]
fn scan_roblox_games() -> Vec<Game> {
    let Some(sober_path) = find_linux_sober_dir() else {
        return Vec::new();
    };
    let (hero_url, cover_url) = curated_external_artwork("roblox", "Roblox").unwrap_or_default();
    let install_dir = if sober_path.is_dir() {
        Some(sober_path.to_string_lossy().to_string())
    } else {
        sober_path.parent().map(|p| p.to_string_lossy().to_string())
    };
    let size_on_disk = if sober_path.is_dir() {
        dir_size_quick(&sober_path)
    } else {
        0
    };

    vec![Game {
        id: "roblox_player".to_string(),
        appid: Some("roblox".to_string()),
        name: "Roblox".to_string(),
        source: "roblox".to_string(),
        size_on_disk,
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: Some("flatpak:org.vinegarhq.Sober".to_string()),
        install_dir,
        hero_url,
        logo_url: String::new(),
        cover_url: cover_url.clone(),
        icon_url: cover_url,
        is_favorite: false,
        tag: "Roblox (Sober)".to_string(),
    }]
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn scan_roblox_games() -> Vec<Game> {
    Vec::new()
}

pub fn scan_other_launcher_games() -> Vec<Game> {
    let mut games = Vec::new();
    games.extend(scan_riot_games());
    games.extend(scan_battlenet_games());
    games.extend(scan_ubisoft_games());
    games.extend(scan_gog_games());
    games.extend(scan_ea_games());
    games.extend(scan_rockstar_games());
    games.extend(scan_recomp_games());
    games.extend(scan_xbox_games());
    games.extend(scan_roblox_games());
    games.extend(scan_prism_games());
    games.extend(scan_multimc_games());
    games.extend(scan_atlauncher_games());

    // The same physical instance can be visible through multiple configured roots
    // or compatible launchers. Keep one library entry per canonical instance path,
    // while preserving separate instances even when their display names match.
    let mut seen_minecraft_instance_paths = HashSet::new();
    games.retain(|game| {
        if matches!(game.source.as_str(), "prism" | "multimc" | "atlauncher") {
            if let Some(path) = game.install_dir.as_deref() {
                return seen_minecraft_instance_paths.insert(canonical_instance_key(Path::new(path)));
            }
        }
        true
    });
    games.extend(scan_roblox_games());
    games
}

pub fn is_external_launcher_source(source: &str) -> bool {
    matches!(
        source,
        "riot" | "battlenet" | "ubisoft" | "gog" | "ea" | "rockstar" | "recomp" | "xbox" | "roblox" | "prism" | "multimc" | "atlauncher"
    )
}

pub fn is_external_launcher_id(id: &str) -> bool {
    crate::plugins::is_plugin_id(id)
        || id.starts_with("riot_")
        || id.starts_with("bnet_")
        || id.starts_with("ubisoft_")
        || id.starts_with("gog_")
        || id.starts_with("ea_")
        || id.starts_with("rockstar_")
        || id.starts_with("recomp_")
        || id.starts_with("xbox_")
        || id.starts_with("roblox_")
        || id.starts_with("prism_")
        || id.starts_with("multimc_")
        || id.starts_with("atlauncher_")
        || id.starts_with("roblox_")
}

pub fn is_ignored_launcher_helper(proc_name: &str) -> bool {
    matches!(
        proc_name,
        "riotclientservices.exe"
            | "riotclientux.exe"
            | "riotclientuxrender.exe"
            | "riotclientcrashhandler.exe"
            | "vgc.exe"
            | "vgtray.exe"
            | "battle.net.exe"
            | "agent.exe"
            | "blizzard uninstaller.exe"
            | "blizzarderror.exe"
            | "upc.exe"
            | "ubisoftgamelauncher.exe"
            | "eadesktop.exe"
            | "eabackgroundservice.exe"
            | "ealauncher.exe"
            | "eaconnect_microsoft.exe"
            | "galaxyclient.exe"
            | "launcherpatcher.exe"
            | "rockstarservice.exe"
            | "rockstarsteamhelper.exe"
            | "socialclubhelper.exe"
            | "galaxyclientservice.exe"
            | "crashpad_handler.exe"
            | "bootstrapper.exe"
            | "bloxstrap.exe"
            | "fishstrap.exe"
            | "bloxstrap.exe"
            | "fishstrap.exe"
            | "explorer.exe"
    )
}

pub fn known_external_process_names(id: &str, name: &str) -> &'static [&'static str] {
    let id_l = id.to_ascii_lowercase();
    let name_l = name.to_ascii_lowercase();
    if id_l == "riot_valorant" || name_l.contains("valorant") {
        &["valorant-win64-shipping.exe", "valorant.exe"]
    } else if id_l == "riot_league_of_legends" || name_l.contains("league of legends") {
        &["league of legends.exe", "leagueclient.exe", "leagueclientux.exe"]
    } else if id_l == "riot_bacon" || name_l.contains("runeterra") {
        &["lor.exe"]
    } else if id_l == "riot_lion" || name_l.contains("2xko") {
        &["2xko.exe", "lion-win64-shipping.exe"]
    } else if id_l == "bnet_prometheus" || name_l.contains("overwatch") {
        &["overwatch.exe"]
    } else if id_l == "bnet_auks" || name_l.contains("call of duty") {
        &["cod.exe", "blackops6.exe", "mwiii.exe", "warzone.exe"]
    } else if id_l == "bnet_fenris" || name_l.contains("diablo iv") {
        &["diablo iv.exe"]
    } else if id_l == "bnet_wow" || name_l.contains("world of warcraft") {
        &["wow.exe", "wowclassic.exe"]
    } else if id_l == "bnet_hs_beta" || name_l.contains("hearthstone") {
        &["hearthstone.exe"]
    } else if id_l == "bnet_s2" || name_l.contains("starcraft") {
        &["sc2_x64.exe", "sc2.exe"]
    } else if id_l == "bnet_osi" || name_l.contains("diablo ii") {
        &["d2r.exe"]
    } else if id_l.starts_with("roblox_") || name_l.contains("roblox") {
        &["robloxplayerbeta.exe", "windows10universal.exe", "robloxplayer", "sober"]
    } else if id_l.starts_with("roblox_") || name_l.contains("roblox") {
        &[
            "robloxplayerbeta.exe",
            "windows10universal.exe",
            "robloxplayer",
            "sober",
        ]
    } else {
        &[]
    }
}

pub fn launch_external_launcher_game(
    id: &str,
    source: &str,
    exe_path: Option<&str>,
    extra_args: Option<&str>,
) -> Result<(), String> {
    let extra_tokens: Vec<&str> = extra_args
        .map(|s| s.split_whitespace().collect())
        .unwrap_or_default();

    if source == "riot" {
        let product = id.strip_prefix("riot_").unwrap_or(id);
        let rc_exe = exe_path
            .map(str::trim)
            .filter(|p| !p.is_empty() && Path::new(p).exists())
            .map(|p| p.to_string())
            .or_else(|| {
                let pd = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
                let raw = fs::read_to_string(Path::new(&pd).join(r"Riot Games\RiotClientInstalls.json")).ok()?;
                parse_riot_installs_json(&raw).0
            })
            .ok_or_else(|| "RiotClientServices.exe introuvable".to_string())?;

        Command::new(&rc_exe)
            .args([
                &format!("--launch-product={product}"),
                "--launch-patchline=live",
            ])
            .spawn()
            .map_err(|e| format!("Impossible de lancer Riot ({product}): {e}"))?;
        return Ok(());
    }

    if source == "recomp" {
        let appid = id.strip_prefix("recomp_").unwrap_or(id);
        return launch_recomp_game(appid, exe_path, &extra_tokens);
    }

    if source == "multimc" {
        let instance = id.strip_prefix("multimc_").unwrap_or(id);
        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .args(["-a", "MultiMC", "--args", "--launch", instance])
                .spawn()
                .map_err(|error| format!("Impossible de lancer l'instance MultiMC ({instance}): {error}"))?;
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        {
            if crate::platform::has_tool("multimc") {
                Command::new("multimc")
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer MultiMC ({instance}): {error}"))?;
                return Ok(());
            }
            return Err("MultiMC est détecté, mais la commande multimc est introuvable.".to_string());
        }
        #[cfg(target_os = "windows")]
        {
            let mut candidates = Vec::new();
            if let Some(appdata) = std::env::var_os("APPDATA") {
                candidates.push(PathBuf::from(appdata).join("MultiMC/MultiMC.exe"));
            }
            if let Some(program_files) = std::env::var_os("PROGRAMFILES") {
                candidates.push(PathBuf::from(program_files).join("MultiMC/MultiMC.exe"));
            }
            if let Some(exe) = candidates.into_iter().find(|path| path.is_file()) {
                Command::new(exe)
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer MultiMC ({instance}): {error}"))?;
                return Ok(());
            }
            if crate::platform::has_tool("MultiMC") {
                Command::new("MultiMC")
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer MultiMC ({instance}): {error}"))?;
                return Ok(());
            }
            return Err("MultiMC est détecté, mais son exécutable est introuvable.".to_string());
        }
    }

    if source == "atlauncher" {
        let instance = id.strip_prefix("atlauncher_").unwrap_or(id);
        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .args(["-a", "ATLauncher", "--args", "--launch", instance])
                .spawn()
                .map_err(|error| format!("Impossible de lancer ATLauncher ({instance}): {error}"))?;
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        {
            if crate::platform::has_tool("atlauncher") {
                Command::new("atlauncher")
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer ATLauncher ({instance}): {error}"))?;
                return Ok(());
            }
            return Err("ATLauncher est détecté, mais la commande atlauncher est introuvable.".to_string());
        }
        #[cfg(target_os = "windows")]
        {
            let mut candidates = Vec::new();
            if let Some(appdata) = std::env::var_os("APPDATA") {
                candidates.push(PathBuf::from(appdata).join("ATLauncher/ATLauncher.exe"));
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                candidates.push(PathBuf::from(local).join("ATLauncher/ATLauncher.exe"));
            }
            if let Some(exe) = candidates.into_iter().find(|path| path.is_file()) {
                Command::new(exe)
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer ATLauncher ({instance}): {error}"))?;
                return Ok(());
            }
            if crate::platform::has_tool("ATLauncher") {
                Command::new("ATLauncher")
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer ATLauncher ({instance}): {error}"))?;
                return Ok(());
            }
            return Err("ATLauncher est détecté, mais son exécutable est introuvable.".to_string());
        }
    }

    if source == "prism" {
        let instance = id.strip_prefix("prism_").unwrap_or(id);
        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .args(["-a", "Prism Launcher", "--args", "--launch", instance])
                .spawn()
                .map_err(|error| format!("Impossible de lancer l'instance Prism ({instance}): {error}"))?;
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        {
            if crate::platform::has_tool("prismlauncher") {
                Command::new("prismlauncher")
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer Prism Launcher ({instance}): {error}"))?;
                return Ok(());
            }
            if crate::platform::has_tool("flatpak") {
                Command::new("flatpak")
                    .args(["run", "org.prismlauncher.PrismLauncher", "--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer Prism Launcher via Flatpak ({instance}): {error}"))?;
                return Ok(());
            }
            return Err("Prism Launcher est détecté, mais son exécutable est introuvable.".to_string());
        }
        #[cfg(target_os = "windows")]
        {
            let mut candidates = Vec::new();
            if let Some(appdata) = std::env::var_os("APPDATA") {
                candidates.push(PathBuf::from(appdata).join("PrismLauncher/prismlauncher.exe"));
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                candidates.push(PathBuf::from(local).join("Programs/PrismLauncher/prismlauncher.exe"));
            }
            if let Some(program_files) = std::env::var_os("PROGRAMFILES") {
                candidates.push(PathBuf::from(program_files).join("PrismLauncher/prismlauncher.exe"));
            }
            if let Some(exe) = candidates.into_iter().find(|path| path.is_file()) {
                Command::new(exe)
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer Prism Launcher ({instance}): {error}"))?;
                return Ok(());
            }
            if crate::platform::has_tool("prismlauncher") {
                Command::new("prismlauncher")
                    .args(["--launch", instance])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer Prism Launcher ({instance}): {error}"))?;
                return Ok(());
            }
            return Err("Prism Launcher est détecté, mais son exécutable est introuvable.".to_string());
        }
    }

    if source == "roblox" {
        let target = exe_path
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "Installation Roblox introuvable".to_string())?;

        #[cfg(target_os = "windows")]
        {
            if let Some(package_uri) = target.strip_prefix("uwp:") {
                Command::new("explorer.exe")
                    .arg(format!("shell:AppsFolder\\{package_uri}"))
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer Roblox (Microsoft Store): {error}"))?;
                return Ok(());
            }
        }

        #[cfg(target_os = "macos")]
        {
            let mut command = Command::new("open");
            command.arg("-a").arg(target);
            if !extra_tokens.is_empty() {
                command.arg("--args").args(&extra_tokens);
            }
            command.spawn().map_err(|error| format!("Impossible de lancer Roblox: {error}"))?;
            return Ok(());
        }

        #[cfg(target_os = "linux")]
        {
            if target == "flatpak:org.vinegarhq.Sober" {
                Command::new("flatpak")
                    .args(["run", "org.vinegarhq.Sober"])
                    .spawn()
                    .map_err(|error| format!("Impossible de lancer Sober: {error}"))?;
                return Ok(());
            }
        }

        let mut command = Command::new(target);
        if !extra_tokens.is_empty() {
            command.args(&extra_tokens);
        }
        command.spawn().map_err(|error| format!("Impossible de lancer Roblox ({target}): {error}"))?;
        return Ok(());
    }

    if source == "rockstar" {
        let install_dir = exe_path.and_then(|e| Path::new(e).parent());
        #[cfg(target_os = "windows")]
        if let (Some(launcher), Some(dir)) = (find_rockstar_launcher_exe(), install_dir) {
            let mut cmd = Command::new(&launcher);
            cmd.arg("-launchTitleInFolder").arg(dir);
            if !extra_tokens.is_empty() { cmd.args(&extra_tokens); }
            cmd.spawn().map_err(|e| format!("Impossible de lancer le Rockstar Games Launcher: {e}"))?;
            return Ok(());
        }
        let exe = exe_path.filter(|p| Path::new(p).is_file()).ok_or_else(|| "Jeu Rockstar introuvable".to_string())?;
        let mut cmd = Command::new(exe);
        if let Some(dir) = install_dir { cmd.current_dir(dir); }
        cmd.args(&extra_tokens).spawn().map_err(|e| format!("Impossible de lancer {exe}: {e}"))?;
        return Ok(());
    }

    if source == "recomp" {
        let appid = id.strip_prefix("recomp_").unwrap_or(id);
        return launch_recomp_game(appid, exe_path, &extra_tokens);
    }

    if source == "rockstar" {
        // Through the launcher (sign-in, updates); the game binary as a fallback.
        let install_dir = exe_path.and_then(|e| Path::new(e).parent());
        #[cfg(target_os = "windows")]
        if let (Some(launcher), Some(dir)) = (find_rockstar_launcher_exe(), install_dir) {
            let mut cmd = Command::new(&launcher);
            cmd.arg("-launchTitleInFolder").arg(dir);
            if !extra_tokens.is_empty() {
                cmd.args(&extra_tokens);
            }
            cmd.spawn()
                .map_err(|e| format!("Impossible de lancer le Rockstar Games Launcher: {e}"))?;
            return Ok(());
        }
        let exe = exe_path
            .filter(|p| Path::new(p).is_file())
            .ok_or_else(|| "Jeu Rockstar introuvable".to_string())?;
        let mut cmd = Command::new(exe);
        if let Some(dir) = install_dir {
            cmd.current_dir(dir);
        }
        cmd.args(&extra_tokens)
            .spawn()
            .map_err(|e| format!("Impossible de lancer {exe}: {e}"))?;
        return Ok(());
    }

    if source == "battlenet" {
        let uid = id.strip_prefix("bnet_").unwrap_or(id);
        if let Some(bnet_exe) = find_battlenet_client_exe() {
            let code = battlenet_launch_code(uid);
            Command::new(&bnet_exe)
                .args([&format!("--exec=launch {code}")])
                .spawn()
                .map_err(|e| format!("Impossible de lancer Battle.net ({code}): {e}"))?;
            return Ok(());
        }
        if let Some(exe) = exe_path.filter(|p| Path::new(p).exists()) {
            let mut cmd = Command::new(exe);
            if let Some(parent) = Path::new(exe).parent() {
                cmd.current_dir(parent);
            }
            if !extra_tokens.is_empty() {
                cmd.args(&extra_tokens);
            }
            cmd.spawn()
                .map_err(|e| format!("Impossible de lancer {exe}: {e}"))?;
            return Ok(());
        }
        return Err("Client Battle.net introuvable".to_string());
    }

    if source == "roblox" {
        #[cfg(target_os = "windows")]
        {
            let target = exe_path
                .map(str::trim)
                .filter(|p| {
                    !p.is_empty() && (p.starts_with("uwp:") || Path::new(p).exists())
                })
                .map(|p| p.to_string())
                .or_else(|| find_windows_roblox_install().map(|(e, _, _)| e))
                .ok_or_else(|| "Client Roblox introuvable".to_string())?;

            if let Some(aumid) = target.strip_prefix("uwp:") {
                let mut cmd = Command::new("explorer.exe");
                cmd.arg(format!("shell:AppsFolder\\{aumid}"));
                crate::platform::no_window(&mut cmd);
                cmd.spawn()
                    .map_err(|e| format!("Impossible de lancer Roblox (UWP): {e}"))?;
                return Ok(());
            }

            let mut cmd = Command::new(&target);
            if let Some(parent) = Path::new(&target).parent() {
                cmd.current_dir(parent);
            }
            if !extra_tokens.is_empty() {
                cmd.args(&extra_tokens);
            }
            cmd.spawn()
                .map_err(|e| format!("Impossible de lancer Roblox ({target}): {e}"))?;
            return Ok(());
        }

        #[cfg(target_os = "macos")]
        {
            let target = exe_path
                .map(str::trim)
                .filter(|p| !p.is_empty() && Path::new(p).exists())
                .map(PathBuf::from)
                .or_else(find_macos_roblox_app);
            let mut cmd = Command::new("open");
            if let Some(app_path) = target {
                cmd.arg(app_path);
            } else {
                cmd.args(["-a", "Roblox"]);
            }
            cmd.spawn()
                .map_err(|e| format!("Failed to launch Roblox: {e}"))?;
            return Ok(());
        }

        #[cfg(target_os = "linux")]
        {
            let mut cmd = Command::new("flatpak");
            cmd.args(["run", "org.vinegarhq.Sober"]);
            if !extra_tokens.is_empty() {
                cmd.args(&extra_tokens);
            }
            cmd.spawn()
                .map_err(|e| format!("Failed to launch Roblox via Sober Flatpak: {e}"))?;
            return Ok(());
        }
    }

    if source == "ubisoft" {
        let uid = id.strip_prefix("ubisoft_").unwrap_or(id);
        let uri = format!("uplay://launch/{uid}/0");
        crate::platform::open_uri(&uri)
            .map_err(|e| format!("Impossible de lancer Ubisoft ({uri}): {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    if source == "gog" {
        let app_name = id.strip_prefix("gog_").unwrap_or(id);
        let uri = crate::heroic_local::heroic_launch_uri("gog", app_name);
        crate::platform::open_uri(&uri)
            .map_err(|e| format!("Impossible de lancer GOG via Heroic ({uri}): {e}"))?;
        return Ok(());
    }

    // GOG, EA, Xbox: launch resolved executable directly
    let exe = exe_path
        .map(str::trim)
        .filter(|p| !p.is_empty() && Path::new(p).exists())
        .ok_or_else(|| format!("Exécutable introuvable pour {id}"))?;
    let mut cmd = Command::new(exe);
    if let Some(parent) = Path::new(exe).parent() {
        cmd.current_dir(parent);
    }
    if !extra_tokens.is_empty() {
        cmd.args(&extra_tokens);
    }
    cmd.spawn()
        .map_err(|e| format!("Impossible de lancer {exe}: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roblox_is_registered_as_external_launcher() {
        assert!(is_external_launcher_source("roblox"));
        assert!(is_external_launcher_id("roblox_player"));
        assert_eq!(
            known_external_process_names("roblox_player", "Roblox"),
            &["robloxplayerbeta.exe", "windows10universal.exe", "robloxplayer", "sober"]
        );
        assert!(get_external_game_details("roblox").is_some());
        assert!(curated_external_artwork("roblox", "Roblox").is_some());
    }

    #[test]
    fn test_prism_custom_instance_dir_from_config() {
        let root = std::env::temp_dir().join("prism-config-test-root");
        let config = root.join("prismlauncher.cfg");
        let _ = fs::create_dir_all(&root);
        fs::write(&config, "InstanceDir=../MinecraftInstances\n").unwrap();
        assert_eq!(
            prism_instances_dir_for_root(root.clone()),
            root.join("../MinecraftInstances")
        );
        let _ = fs::remove_file(config);
        let _ = fs::remove_dir(root);
    }

    #[test]
    fn test_parse_prism_instance_stats() {
        let raw = "name=Survie\ntotalTimePlayed=275193\nlastLaunchTime=1735689600000\nlastTimePlayed=3600\n";
        assert_eq!(parse_prism_instance_stats(raw), (275193, 1735689600, 3600));
        assert_eq!(parse_prism_instance_stats("totalTimePlayed=-1\nlastLaunchTime=0"), (0, 0, 0));
    }

    #[test]
    fn test_parse_prism_instance_name() {
        assert_eq!(
            parse_prism_instance_name("name=Survie moddé\niconKey=default", "instance"),
            "Survie moddé"
        );
        assert_eq!(parse_prism_instance_name("iconKey=default", "folder"), "folder");
    }

    #[test]
    fn test_prism_is_registered_as_external_launcher() {
        assert!(is_external_launcher_source("prism"));
        assert!(is_external_launcher_id("prism_Survie moddé"));
    }

    #[test]
    fn test_multimc_is_registered_as_external_launcher() {
        assert!(is_external_launcher_source("multimc"));
        assert!(is_external_launcher_id("multimc_survie"));
    }

    #[test]
    fn test_atlauncher_instance_name_and_registration() {
        let raw = r#"{"launcher":{"name":"Pack survie"}}"#;
        assert_eq!(atlauncher_instance_name(raw, "fallback"), "Pack survie");
        assert_eq!(atlauncher_instance_name("{}", "folder"), "folder");
        assert!(is_external_launcher_source("atlauncher"));
        assert!(is_external_launcher_id("atlauncher_pack"));
    }

    #[test]
    fn test_canonical_instance_key_normalizes_same_path() {
        let path = Path::new(".");
        assert_eq!(canonical_instance_key(path), canonical_instance_key(path));
    }

    #[test]
    fn reads_recomp_launcher_library() {
        let root = std::env::temp_dir().join(format!("kuro-recomp-{}", std::process::id()));
        let game_dir = root.join("Games").join("Zelda64Recomp");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(root.join("cover.png"), b"x").unwrap();
        let raw = serde_json::json!({
            "format": 4,
            "installed": {
                "zelda64recomp": {
                    "id": "zelda64recomp",
                    "name": "Zelda64Recomp",
                    "game": "The Legend of Zelda: Majora's Mask",
                    "tag": "v1.2.0",
                    "path": game_dir,
                    "exe": "Zelda64Recompiled.exe",
                    "played_secs": 3720,
                    "last_played": 1_765_000_000u64,
                    "cover_file": "cover.png"
                },
                "gone": { "id": "gone", "name": "Gone", "tag": "v1", "path": root.join("missing") }
            },
            "settings": {}
        })
        .to_string();
        let games = parse_recomp_library(&raw, &root);
        assert_eq!(games.len(), 1, "uninstalled folders are skipped");
        let g = &games[0];
        assert_eq!(g.id, "recomp_zelda64recomp");
        assert_eq!(g.appid.as_deref(), Some("zelda64recomp"));
        assert_eq!(g.name, "The Legend of Zelda: Majora's Mask");
        assert_eq!(g.playtime_minutes, 62);
        assert!(g.exe_path.as_deref().unwrap().ends_with("Zelda64Recompiled.exe"));
        assert!(g.cover_url.ends_with("cover.png"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rockstar_picks_real_game_binary() {
        let dir = std::env::temp_dir().join(format!("kuro-rockstar-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for f in ["GTA5_BE.exe", "GTAVLanguageSelect.exe", "GTA5.exe", "PlayGTAV.exe", "uninstall.exe"] {
            fs::write(dir.join(f), b"").unwrap();
        }
        let exe = rockstar_game_exe(&dir, "Grand Theft Auto V").unwrap();
        assert!(exe.ends_with("GTA5.exe"), "{exe}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Prints this machine's Rockstar library: `cargo test rockstar_local_scan -- --ignored --nocapture`.
    #[cfg(target_os = "windows")]
    #[test]
    #[ignore]
    fn rockstar_local_scan() {
        for g in scan_rockstar_games() {
            println!("{} | {} | {:?} | {:?}", g.id, g.name, g.exe_path, g.install_dir);
        }
        println!("launcher: {:?}", find_rockstar_launcher_exe());
    }

    #[test]
    fn test_parse_riot_client_installs_json() {
        let raw = r#"{
            "associated_client": {
                "D:/Jeux/Valorant/Riot Games/League of Legends/": "D:/Jeux/Valorant/Riot Games/Riot Client/RiotClientServices.exe",
                "D:/Jeux/Valorant/Riot Games/VALORANT/live/": "D:/Jeux/Valorant/Riot Games/Riot Client/RiotClientServices.exe"
            },
            "rc_live": "D:/Jeux/Valorant/Riot Games/Riot Client/RiotClientServices.exe"
        }"#;
        let (rc, installs) = parse_riot_installs_json(raw);
        assert!(rc.unwrap().ends_with("RiotClientServices.exe"));
        assert_eq!(installs.len(), 2);
        assert!(installs.iter().any(|(p, _, _)| p == "valorant"));
        assert!(installs.iter().any(|(p, _, _)| p == "league_of_legends"));
    }

    #[test]
    fn test_extract_battlenet_uid_and_product_code() {
        let s = r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=frFR --uid=prometheus --displayname="Overwatch""#;
        let uid = extract_battlenet_uid(s).expect("uid");
        assert_eq!(uid, "prometheus");
        assert_eq!(battlenet_launch_code(&uid), "Pro");
        assert_eq!(battlenet_launch_code("auks"), "AUKS");
    }

    #[test]
    fn test_parse_xbox_game_config() {
        let xml = r#"<Game configVersion="1">
          <Identity Name="Test.Game" Publisher="CN=Test" Version="1.0.0.0"/>
          <ExecutableList>
            <Executable Name="Game-Win64.exe" Id="Game"/>
          </ExecutableList>
          <ShellVisuals DefaultDisplayName="Halo Infinite" PublisherDisplayName="Xbox Game Studios"/>
        </Game>"#;
        let cfg = parse_xbox_game_config(xml).expect("parsed");
        assert_eq!(cfg.name, "Halo Infinite");
        assert_eq!(cfg.exe.as_deref(), Some("Game-Win64.exe"));
    }
}
