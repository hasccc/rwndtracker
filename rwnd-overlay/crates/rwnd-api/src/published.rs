use crate::public::PublicClient;
use rwnd_core::model::{LobbySnapshot, TeamSide};
use scraper::{Html, Selector};

pub struct ResultBoard {
    pub lobby: LobbySnapshot,
    pub title: String,
    pub rounds: Vec<TeamSide>,
}

fn css(s: &str) -> Selector {
    Selector::parse(s).expect("static selector")
}

fn guid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
fn latest_path(page: &str) -> Option<String> {
    let html = Html::parse_document(page);
    let path = html
        .select(&css("a[href^='/sl/matches/']"))
        .next()?
        .attr("href")?;
    guid(path.strip_prefix("/sl/matches/")?).then(|| path.to_owned())
}

impl PublicClient {
    pub fn latest_id(&mut self, id: &str, active: impl Fn() -> bool) -> Option<String> {
        if !guid(id) {
            return None;
        }
        let path = latest_path(&self.page(&format!("/players/{id}"), active).ok()?)?;
        Some(path.rsplit('/').next()?.into())
    }
    pub fn published(&mut self, id: &str, active: impl Fn() -> bool + Copy) -> Option<ResultBoard> {
        if !guid(id) {
            return None;
        }
        let path = latest_path(&self.page(&format!("/players/{id}"), active).ok()?)?;
        let html = Html::parse_document(&self.page(&path, active).ok()?);
        let text = |s: &str| {
            html.select(&css(s))
                .next()
                .map(|e| e.text().collect::<String>().trim().to_owned())
        };
        if text(".match-detail-header .status-tag")? != "Completed" {
            return None;
        }
        let map = text(".match-detail-header h1")?;
        let a = text(".match-final-score .team-a")?.parse::<u8>().ok()?;
        let b = text(".match-final-score .team-b")?.parse::<u8>().ok()?;
        let mut roster = Vec::new();
        for (class, side) in [("team-a", TeamSide::Attack), ("team-b", TeamSide::Defense)] {
            let selector = css(&format!(
                ".match-scoreboard .team-header.{class} + div .standings-player"
            ));
            let mut count = 0;
            for link in html.select(&selector) {
                let key = link
                    .attr("href")?
                    .strip_prefix("/players/")?
                    .split('?')
                    .next()?;
                let name = link
                    .select(&css("strong"))
                    .next()?
                    .text()
                    .collect::<String>();
                count += 1;
                if !guid(key)
                    || name.trim().is_empty()
                    || count > 5
                    || roster.iter().any(|(k, _, _)| k == &key)
                {
                    return None;
                }
                roster.push((key, name, side));
            }
            if count == 0 {
                return None;
            }
        }
        if !roster.iter().any(|(key, _, _)| *key == id) {
            return None;
        }
        let mut players = Vec::new();
        for (key, name, side) in roster {
            if !active() {
                return None;
            }
            let mut row = self
                .search(&name, active)
                .ok()?
                .players
                .into_iter()
                .find(|p| p.profile.id == key)?;
            row.side = side;
            row.is_self = key == id;
            players.push(row);
        }
        let rounds = html
            .select(&css(".round-card strong"))
            .filter_map(|s| match s.attr("class")? {
                "team-a" => Some(TeamSide::Attack),
                "team-b" => Some(TeamSide::Defense),
                _ => None,
            })
            .collect();
        Some(ResultBoard {
            lobby: LobbySnapshot {
                match_id: path.rsplit('/').next()?.into(),
                players,
                is_live: false,
                fetched_at: rwnd_core::now_unix(),
                operators: vec![],
            },
            title: format!("{}   {a} – {b}", map.to_uppercase()),
            rounds,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_untrusted_links() {
        assert!(latest_path("<a href='/sl/matches/../../private'>").is_none());
        assert!(latest_path("<a href='https://example.org/sl/matches/x'>").is_none());
    }
    #[test]
    #[ignore]
    fn published_roster() {
        let mut c = PublicClient::new(&Default::default());
        let b = c
            .published("5e506562-8cec-4158-ba70-4f53247e18ea", || true)
            .expect("published roster");
        assert!(!b.lobby.is_live);
        assert_eq!(b.lobby.players.iter().filter(|p| p.is_self).count(), 1);
        assert!(b.lobby.attackers().count() > 0 && b.lobby.defenders().count() > 0);
        assert!(!b.rounds.is_empty());
    }
}
