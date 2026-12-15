use crate::{ranked, throttle::TokenBucket};
use rwnd_core::{
    config::ApiConfig,
    model::{LobbyPlayer, LobbySnapshot},
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const SITE: &str = "https://rwnd.gg";
pub struct PublicClient {
    http: ureq::Agent,
    limit: TokenBucket,
    ttl: Duration,
    pages: HashMap<String, (Instant, String)>,
}

impl PublicClient {
    pub fn new(config: &ApiConfig) -> Self {
        let http = ureq::Agent::config_builder()
            .user_agent(&config.user_agent)
            .timeout_global(Some(Duration::from_secs(8)))
            .max_redirects(0)
            .build()
            .new_agent();
        Self {
            http,
            limit: TokenBucket::new_per_min(config.rate_limit_per_min),
            ttl: Duration::from_secs(config.cache_ttl_secs),
            pages: HashMap::new(),
        }
    }
    pub(crate) fn page(&mut self, path: &str, active: impl Fn() -> bool) -> Result<String, String> {
        self.pages.retain(|_, (when, _)| when.elapsed() < self.ttl);
        if let Some((_, html)) = self.pages.get(path) {
            return Ok(html.clone());
        }
        while !self.limit.try_acquire(Instant::now(), 1.) {
            if !active() {
                return Err("Lookup cancelled".into());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let html = self
            .http
            .get(format!("{SITE}{path}"))
            .call()
            .map_err(|e| e.to_string())?
            .body_mut()
            .with_config()
            .limit(2_000_000)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        if self.pages.len() >= 32 {
            if let Some(oldest) = self
                .pages
                .iter()
                .min_by_key(|(_, v)| v.0)
                .map(|(key, _)| key.clone())
            {
                self.pages.remove(&oldest);
            }
        }
        self.pages
            .insert(path.into(), (Instant::now(), html.clone()));
        Ok(html)
    }
    pub fn player_name(&mut self, id: &str, active: impl Fn() -> bool) -> Option<String> {
        let html = self.page(&format!("/players/{id}"), active).ok()?;
        let doc = scraper::Html::parse_document(&html);
        let selector = scraper::Selector::parse(".profile-title h1").ok()?;
        let name = doc.select(&selector).next()?.text().collect::<String>();
        (!name.trim().is_empty()).then(|| name.trim().to_owned())
    }
    pub fn search(
        &mut self,
        name: &str,
        active: impl Fn() -> bool,
    ) -> Result<LobbySnapshot, String> {
        let mut path = "/leaderboard".to_owned();
        if !name.trim().is_empty() {
            use std::fmt::Write;
            path.push_str("?search=");
            for b in name.trim().bytes() {
                let _ = write!(path, "%{b:02X}");
            }
        }
        ranked::standings(&self.page(&path, active)?, name)
    }
    pub fn details(
        &mut self,
        player: &mut LobbyPlayer,
        attack: bool,
        active: impl Fn() -> bool,
    ) -> Result<(), String> {
        let side = if attack { "attack" } else { "defense" };
        let page = self.page(
            &format!(
                "/players/{}?playlist=Ranked&opSide={side}",
                player.profile.id
            ),
            active,
        )?;
        ranked::enrich(&page, player, attack);
        Ok(())
    }
    pub fn picture(&self, url: &str) -> Option<image::RgbaImage> {
        if ![
            "https://rwnd.gg/",
            "https://static.stats.cc/siege/ranks/",
            "https://cdn.discordapp.com/avatars/",
            "https://avatars.akamai.steamstatic.com/",
            "https://avatars.steamstatic.com/",
            "https://media.discordapp.net/avatars/",
        ]
        .iter()
        .any(|prefix| url.starts_with(prefix))
        {
            return None;
        }
        let data = self
            .http
            .get(url)
            .call()
            .ok()?
            .body_mut()
            .with_config()
            .limit(2_000_000)
            .read_to_vec()
            .ok()?;
        let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(2048);
        limits.max_image_height = Some(2048);
        reader.limits(limits);
        Some(reader.decode().ok()?.thumbnail(96, 96).into_rgba8())
    }
}

pub fn badge_url(badge: &str, pos: Option<u32>) -> String {
    match (badge, pos) {
        ("champions" | "champion", Some(n @ 1..=9999)) => {
            format!("https://static.stats.cc/siege/ranks/champion-position-{n}-small.webp")
        }
        ("diamond", _) => format!("{SITE}/assets/ranks/sl/diamond.png"),
        ("champions" | "champion", _) => format!("{SITE}/assets/ranks/sl/champions.png"),
        _ => format!("https://static.stats.cc/siege/ranks/{badge}-small.webp"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asset_rules() {
        assert!(badge_url("champions", Some(9999)).ends_with("champion-position-9999-small.webp"));
        assert!(badge_url("champions", Some(10000)).ends_with("champions.png"));
        assert!(badge_url("diamond", Some(57)).ends_with("/sl/diamond.png"));
        assert!(badge_url("emerald-iii", None).ends_with("emerald-iii-small.webp"));
    }
    #[test]
    #[ignore = "public RWND integration"]
    fn public_player() {
        let mut client = PublicClient::new(&ApiConfig::default());
        let mut board = client.search("pat", || true).expect("leaderboard");
        let player = board
            .players
            .iter_mut()
            .find(|p| p.profile.display_name == "pat")
            .expect("pat");
        for attack in [true, false] {
            client
                .details(player, attack, || true)
                .expect("ranked profile");
        }
        let p = &player.profile;
        assert!(p.ranked.best.is_some());
        assert!(client
            .picture(p.avatar_url.as_deref().expect("avatar"))
            .is_some());
        assert!(client
            .picture(&badge_url(&p.ranked.badge, p.leaderboard_pos))
            .is_some());
        println!(
            "{} {:?} {:?} {:?} {:?} {:?} {:?}",
            p.display_name,
            p.rating_rp,
            p.ranked,
            p.leaderboard_pos,
            p.level,
            player.most_used_attacker,
            player.most_used_defender
        );
        assert!(player.most_used_attacker.is_some() && player.most_used_defender.is_some());
    }
}
