use rwnd_core::{
    model::{LobbyPlayer, LobbySnapshot, OperatorRef, PlayerProfile, RankTier, TeamSide},
    now_unix,
    ranked::Ranked,
};
use scraper::{ElementRef, Html, Selector};

fn css(s: &str) -> Selector {
    Selector::parse(s).expect("static CSS selector")
}
fn txt(e: ElementRef<'_>) -> String {
    e.text().collect::<String>().trim().to_owned()
}
fn number<T: std::str::FromStr>(s: &str) -> Option<T> {
    s.trim().trim_end_matches('%').replace(',', "").parse().ok()
}

fn tier(badge: &str) -> RankTier {
    use RankTier::*;
    match badge.split('-').next().unwrap_or_default() {
        "champions" | "champion" => Champion,
        "diamond" => Diamond,
        "emerald" => Emerald,
        "platinum" => Platinum,
        "gold" => Gold,
        "silver" => Silver,
        "bronze" => Bronze,
        "copper" => Copper,
        "unranked" => Unranked,
        _ => Unknown,
    }
}

fn strength(badge: &str) -> (u8, u8) {
    use RankTier::*;
    let weight = match tier(badge) {
        Champion => 8,
        Diamond => 7,
        Emerald => 6,
        Platinum => 5,
        Gold => 4,
        Silver => 3,
        Bronze => 2,
        Copper => 1,
        _ => 0,
    };
    let division = match badge.split('-').nth(1) {
        Some("i") => 5,
        Some("ii") => 4,
        Some("iii") => 3,
        Some("iv") => 2,
        Some("v") => 1,
        _ => 0,
    };
    (weight, division)
}

fn row(tr: ElementRef<'_>) -> Option<LobbyPlayer> {
    let link = tr.select(&css(".standings-player")).next()?;
    let id = link.attr("href")?.strip_prefix("/players/")?;
    if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return None;
    }
    let name = txt(link.select(&css("span")).next()?);
    let avatar_url = link
        .select(&css("img"))
        .next()
        .and_then(|img| img.attr("src"))
        .map(String::from);
    let badge = tr
        .select(&css(".rank-badge"))
        .next()?
        .attr("data-rank-icon")
        .unwrap_or("unranked");
    let cells: Vec<_> = tr.select(&css("td")).map(txt).collect();
    if cells.len() != 14 {
        return None;
    }
    let ranked = Ranked {
        badge: badge.into(),
        kd: number(&cells[9]),
        win_percent: number(&cells[8]),
        hs_percent: number(&cells[12]),
        ..Ranked::default()
    };
    let p = PlayerProfile {
        id: id.into(),
        display_name: name,
        rank_tier: tier(badge),
        ranked,
        avatar_url,
        leaderboard_pos: number(&cells[0]),
        rating_rp: number(&cells[3]),
        level: number(&cells[4])?,
        matches_played: number(&cells[5])?,
        wins: number(&cells[6])?,
        losses: number(&cells[7])?,
        kills: number(&cells[10])?,
        deaths: number(&cells[11])?,
        headshots: 0,
        abandons: number(&cells[13])?,
        updated_at: now_unix(),
    };
    Some(LobbyPlayer {
        profile: p,
        side: TeamSide::Attack,
        is_self: false,
        most_used_attacker: None,
        most_used_defender: None,
        stack_mates: vec![],
    })
}

pub fn standings(html: &str, query: &str) -> Result<LobbySnapshot, String> {
    let doc = Html::parse_document(html);
    let mut players: Vec<_> = doc
        .select(&css("tr[data-player-row]"))
        .filter_map(row)
        .collect();
    if players.is_empty() && !html.contains("No players found") {
        return Err("Leaderboard unavailable".into());
    }
    players.sort_by_key(|p| !p.profile.display_name.eq_ignore_ascii_case(query.trim()));
    players.truncate(10);
    for p in players.iter_mut().skip(5) {
        p.side = TeamSide::Defense;
    }
    Ok(LobbySnapshot {
        match_id: String::new(),
        players,
        is_live: false,
        fetched_at: now_unix(),
        operators: vec![],
    })
}

fn shadow_rank(rating: u32) -> String {
    let (base, n) = match rating {
        4400.. => return "diamond".into(),
        3200.. => ("platinum", (rating - 3200) / 400 + 2),
        2600.. => ("gold", (rating - 2600) / 200 + 2),
        2100.. => ("silver", (rating - 2100) / 100),
        1600.. => ("bronze", (rating - 1600) / 100),
        _ => ("copper", rating.saturating_sub(1100) / 100),
    };
    format!("{base}-{}", ["v", "iv", "iii", "ii", "i"][n as usize])
}

pub fn enrich(html: &str, player: &mut LobbyPlayer, attack: bool) {
    let doc = Html::parse_document(html);
    let r = &mut player.profile.ranked;
    let mut best = r.best.clone().unwrap_or_else(|| r.badge.clone());
    for season in doc.select(&css(".season-record")) {
        let Some(img) = season.select(&css("img")).next() else {
            continue;
        };
        let Some(badge) = img.attr("data-rank-icon") else {
            continue;
        };
        let mut candidate = badge.to_owned();
        if let Some(peak) = season
            .select(&css("small"))
            .find_map(|s| number::<u32>(txt(s).strip_prefix("Recorded peak ")?))
        {
            r.peak = Some(r.peak.unwrap_or(0).max(peak));
            if img
                .attr("src")
                .is_some_and(|s| s.starts_with("/assets/ranks/sl/"))
                && strength(&shadow_rank(peak)) > strength(badge)
            {
                candidate = shadow_rank(peak);
            }
        }
        if strength(&candidate) > strength(&best) {
            best = candidate;
        }
    }
    if doc.select(&css(".season-record")).next().is_some() {
        r.best = Some(best);
    }
    let op = doc
        .select(&css(".operator-table tbody tr"))
        .filter_map(|tr| {
            let th = tr.select(&css("th")).next()?;
            let id = th
                .select(&css("img"))
                .next()?
                .attr("src")?
                .strip_prefix("/assets/operators/")?
                .strip_suffix(".webp")?;
            let rounds = number::<u32>(&txt(tr.select(&css("td")).next()?))?;
            Some((
                rounds,
                OperatorRef {
                    id: id.into(),
                    name: txt(th),
                },
            ))
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, op)| op);
    if attack {
        player.most_used_attacker = op;
    } else {
        player.most_used_defender = op;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_search_is_not_a_parse_failure() {
        assert!(standings("<h2>No players found</h2>", "missing")
            .expect("empty")
            .players
            .is_empty());
        assert!(standings("503", "missing").is_err());
    }
    #[test]
    fn thresholds() {
        for (rating, badge) in [
            (0, "copper-v"),
            (1599, "copper-i"),
            (2100, "silver-v"),
            (2600, "gold-iii"),
            (4399, "platinum-i"),
            (4400, "diamond"),
            (5000, "diamond"),
        ] {
            assert_eq!(shadow_rank(rating), badge);
        }
        assert!(strength("diamond") > strength("platinum-i"));
    }
    #[test]
    fn leaderboard_and_season_peaks() {
        let html = r#"<table><tr data-player-row><td>1,234</td><td><a class="standings-player" href="/players/5e506562-8cec-4158-ba70-4f53247e18ea"><img src="/avatar"><span>Test</span></a></td><td><img class="rank-badge" data-rank-icon="gold-i"></td><td>3,120</td><td>77</td><td>25</td><td>15</td><td>10</td><td>60%</td><td>1.22</td><td>61</td><td>50</td><td>31%</td><td>0</td></tr></table>"#;
        let mut l = standings(html, "test").expect("row");
        let p = &mut l.players[0];
        assert_eq!(p.profile.leaderboard_pos, Some(1234));
        assert_eq!(p.profile.ranked.win_percent, Some(60.));
        assert_eq!(p.profile.ranked.kd, Some(1.22));
        enrich(
            r#"<a class="season-record"><img src="/assets/ranks/hd/diamond.png" data-rank-icon="diamond"><small>Recorded peak 5,259</small></a><table class="operator-table"><tr><th><img src="/assets/operators/ash.webp">Ash</th><td>4</td></tr><tr><th><img src="/assets/operators/iq.webp">IQ</th><td>16</td></tr></table>"#,
            p,
            true,
        );
        assert_eq!(p.profile.ranked.best.as_deref(), Some("diamond"));
        assert_eq!(p.most_used_attacker.as_ref().expect("attack").name, "IQ");
        enrich(
            r#"<a class="season-record"><img src="/assets/ranks/sl/diamond.png" data-rank-icon="diamond"><small>Recorded peak 5,768</small></a>"#,
            p,
            false,
        );
        assert_eq!(p.profile.ranked.best.as_deref(), Some("diamond"));
        assert_eq!(p.profile.ranked.peak, Some(5768));
        let frame = rwnd_core::ranked::MatchFrame {
            revision: 2,
            lobby: LobbySnapshot {
                match_id: "match".into(),
                ..l
            },
            map: String::new(),
            playlist: String::new(),
            rounds: vec![],
        };
        assert!(frame.accepts(Some(("match", 1))));
        assert!(!frame.accepts(Some(("match", 2))));
    }
}
