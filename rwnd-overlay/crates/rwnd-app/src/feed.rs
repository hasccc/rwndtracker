use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use rwnd_api::public::{badge_url, PublicClient};
use rwnd_core::{
    config::ApiConfig,
    model::{LobbyPlayer, LobbySnapshot},
    ranked::MatchFrame,
    state::WsStatus,
};
use rwnd_ui::state::{Art, UiState};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
};

enum Update {
    Published(String, Vec<rwnd_core::model::TeamSide>),
    Account(String, String),
    Board(LobbySnapshot, bool),
    Detail(Box<LobbyPlayer>),
    Picture(String, Art, TextureHandle),
    Done(Option<String>),
}
enum Request {
    Search(String, Option<String>, bool, Option<(String, bool)>),
    Match(Box<LobbySnapshot>),
}

pub struct Feed {
    tx: Sender<(u64, Request)>,
    rx: Receiver<(u64, Update)>,
    generation: Arc<AtomicU64>,
    frames: Receiver<MatchFrame>,
}
impl Feed {
    pub fn new(ctx: Context, config: ApiConfig, frames: Receiver<MatchFrame>) -> Self {
        let (tx, work) = mpsc::channel();
        let (out, rx) = mpsc::channel();
        let generation = Arc::new(AtomicU64::new(0));
        let current = generation.clone();
        std::thread::spawn(move || {
            let mut client = PublicClient::new(&config);
            let (images, jobs) = mpsc::sync_channel::<(u64, String, Art, String)>(40);
            let version_now = current.clone();
            let painter = ctx.clone();
            let results = out.clone();
            std::thread::spawn(move || {
                let images = PublicClient::new(&config);
                let mut textures = HashMap::new();
                while let Ok((version, id, kind, url)) = jobs.recv() {
                    if version_now.load(Ordering::Relaxed) != version {
                        continue;
                    }
                    if textures.len() >= 128 {
                        textures.clear();
                    }
                    if !textures.contains_key(&url) {
                        let Some(img) = images.picture(&url) else {
                            continue;
                        };
                        let size = [img.width() as usize, img.height() as usize];
                        let tex = painter.load_texture(
                            "rwnd",
                            ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                            TextureOptions::LINEAR,
                        );
                        textures.insert(url.clone(), tex);
                    }
                    if let Some(tex) = textures.get(&url) {
                        if results
                            .send((version, Update::Picture(id, kind, tex.clone())))
                            .is_err()
                        {
                            break;
                        }
                        painter.request_repaint();
                    }
                }
            });
            while let Ok((version, job)) = work.recv() {
                let active = || current.load(Ordering::Relaxed) == version;
                if !active() {
                    continue;
                }
                let send = |event| {
                    if active() && out.send((version, event)).is_ok() {
                        ctx.request_repaint();
                    }
                };
                let mut board = match job {
                    Request::Search(name, identity, leaderboard, previous) => {
                        let account = identity.and_then(|id| {
                            let username = client.player_name(&id, active)?;
                            send(Update::Account(id.clone(), username.clone()));
                            Some((id, username))
                        });
                        if let (Some((id, _)), Some((last, complete))) = (&account, &previous) {
                            if *complete && client.latest_id(id, active).as_ref() == Some(last) {
                                send(Update::Done(None));
                                continue;
                            }
                        }
                        let published = account
                            .as_ref()
                            .filter(|_| name.trim().is_empty() && !leaderboard)
                            .and_then(|(id, _)| client.published(id, active));
                        if let Some(result) = published {
                            send(Update::Board(result.lobby.clone(), false));
                            send(Update::Published(result.title, result.rounds));
                            result.lobby
                        } else if previous.is_some() {
                            send(Update::Done(Some(
                                "Refresh failed · showing previous result".into(),
                            )));
                            continue;
                        } else {
                            match client.search(&name, active) {
                                Ok(mut board) => {
                                    if name.trim().is_empty() {
                                        if let Some((id, username)) = account {
                                            let mine = client
                                                .search(&username, active)
                                                .ok()
                                                .and_then(|list| {
                                                    list.players
                                                        .into_iter()
                                                        .find(|p| p.profile.id == id)
                                                });
                                            if let Some(me) = mine {
                                                pin_player(&mut board, me);
                                            }
                                        }
                                    }
                                    send(Update::Board(board.clone(), !name.trim().is_empty()));
                                    board
                                }
                                Err(e) => {
                                    send(Update::Done(Some(e)));
                                    continue;
                                }
                            }
                        }
                    }
                    Request::Match(lobby) => *lobby,
                };
                let picture = |id: &str, kind: Art, url: String| {
                    if active() {
                        let _ = images.send((version, id.to_owned(), kind, url));
                    }
                };
                let mut issue = None;
                for p in &mut board.players {
                    if !active() {
                        break;
                    }
                    let id = p.profile.id.clone();
                    let a = &p.profile;
                    if let Some(url) = &a.avatar_url {
                        picture(
                            &id,
                            Art::Avatar,
                            if url.starts_with('/') {
                                format!("https://rwnd.gg{url}")
                            } else {
                                url.clone()
                            },
                        );
                    }
                    if !matches!(a.ranked.badge.as_str(), "" | "unranked") {
                        picture(
                            &id,
                            Art::Current,
                            badge_url(&a.ranked.badge, a.leaderboard_pos),
                        );
                    }
                }
                for p in &mut board.players {
                    if !active() {
                        break;
                    }
                    let id = p.profile.id.clone();
                    for attack in [true, false] {
                        if !active() {
                            break;
                        }
                        if let Err(e) = client.details(p, attack, active) {
                            issue = Some(e);
                            continue;
                        }
                        let op = if attack {
                            &p.most_used_attacker
                        } else {
                            &p.most_used_defender
                        };
                        if let Some(o) = op {
                            picture(
                                &id,
                                if attack { Art::Attack } else { Art::Defense },
                                format!("https://rwnd.gg/assets/operators/{}.webp", o.id),
                            );
                        }
                    }
                    if let Some(badge) = &p.profile.ranked.best {
                        if badge != &p.profile.ranked.badge && badge != "unranked" {
                            picture(&id, Art::Best, badge_url(badge, None));
                        }
                    }
                    send(Update::Detail(Box::new(p.clone())));
                }
                send(Update::Done(issue));
            }
        });
        Self {
            tx,
            rx,
            generation,
            frames,
        }
    }
    fn request(&self, job: Request, state: &mut UiState) {
        let v = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        state.loading = self.tx.send((v, job)).is_ok();
        state.last_error = None;
    }
    pub fn poll(&self, state: &mut UiState) {
        if state.lookup {
            state.lookup = false;
            self.request(
                Request::Search(
                    state.query.clone(),
                    state.local_id.clone(),
                    state.leaderboard,
                    state
                        .lobby
                        .as_ref()
                        .filter(|l| {
                            !l.match_id.is_empty()
                                && !l.is_live
                                && state.query.trim().is_empty()
                                && !state.leaderboard
                        })
                        .map(|l| (l.match_id.clone(), state.last_error.is_none())),
                ),
                state,
            );
        }
        while let Ok(frame) = self.frames.try_recv() {
            let previous = state
                .lobby
                .as_ref()
                .map(|l| (l.match_id.as_str(), state.revision));
            if !frame.accepts(previous) {
                continue;
            }
            let same = state.lobby.as_ref().is_some_and(|l| {
                l.match_id == frame.lobby.match_id
                    && l.players.iter().map(|p| &p.profile.id).eq(frame
                        .lobby
                        .players
                        .iter()
                        .map(|p| &p.profile.id))
            });
            state.filtered = false;
            state.search_open = false;
            state.revision = frame.revision;
            state.map = frame.map;
            state.playlist = frame.playlist;
            state.rounds = frame.rounds;
            state.ws_status = if frame.lobby.is_live {
                WsStatus::Connected
            } else {
                WsStatus::Offline
            };
            let mut lobby = frame.lobby;
            if same {
                for (old, new) in state
                    .lobby
                    .iter()
                    .flat_map(|l| &l.players)
                    .zip(&mut lobby.players)
                {
                    new.profile.ranked.clone_from(&old.profile.ranked);
                    new.most_used_attacker.clone_from(&old.most_used_attacker);
                    new.most_used_defender.clone_from(&old.most_used_defender);
                }
            } else {
                self.request(Request::Match(Box::new(lobby.clone())), state);
            }
            replace(state, lobby, !same);
        }
        while let Ok((v, event)) = self.rx.try_recv() {
            if v != self.generation.load(Ordering::Relaxed) {
                continue;
            }
            match event {
                Update::Account(id, name) => {
                    if state.local_id.as_ref() == Some(&id) {
                        tracing::info!("Public account resolved");
                        state.local_name = Some(name);
                    }
                }
                Update::Published(title, rounds) => {
                    state.map = title;
                    state.rounds = rounds;
                }
                Update::Board(board, filtered) => {
                    state.map.clear();
                    state.filtered = filtered;
                    state.ws_status = WsStatus::Offline;
                    state.rounds.clear();
                    replace(state, board, true);
                }
                Update::Detail(player) => {
                    if let Some(row) = state
                        .lobby
                        .iter_mut()
                        .flat_map(|l| &mut l.players)
                        .find(|p| p.profile.id == player.profile.id)
                    {
                        row.profile.ranked = player.profile.ranked;
                        row.most_used_attacker = player.most_used_attacker;
                        row.most_used_defender = player.most_used_defender;
                    }
                }
                Update::Picture(id, kind, texture) => {
                    state.pictures.entry(id).or_default().insert(kind, texture);
                }
                Update::Done(err) => {
                    state.loading = false;
                    state.last_error = err;
                }
            }
        }
    }
}
fn pin_player(board: &mut LobbySnapshot, mut me: LobbyPlayer) {
    me.is_self = true;
    board.players.retain(|p| p.profile.id != me.profile.id);
    board.players.insert(0, me);
    board.players.truncate(10);
    for (i, row) in board.players.iter_mut().enumerate() {
        row.side = if i < 5 {
            rwnd_core::model::TeamSide::Attack
        } else {
            rwnd_core::model::TeamSide::Defense
        };
    }
}
fn replace(state: &mut UiState, mut lobby: LobbySnapshot, reset: bool) {
    if let Some(id) = &state.local_id {
        for p in &mut lobby.players {
            p.is_self = p.profile.id == *id;
        }
    }
    if reset {
        state.pictures.clear();
        state.selected = None;
        state.tag_filter.clear();
        state.tag_input.clear();
        state.stack_groups.clear();
        state.session = Default::default();
        state.recent_matches.clear();
    }
    state.lobby = Some(lobby);
}
impl Drop for Feed {
    fn drop(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rwnd_core::model::TeamSide;
    #[test]
    fn roster_parses() {
        assert_eq!(roster().players.len(), 10);
    }
    fn roster() -> LobbySnapshot {
        let mut board = rwnd_api::ranked::standings("No players found", "").unwrap();
        board.match_id = "match".into();
        board.is_live = true;
        for i in 0..10 {
            board.players.push(LobbyPlayer {
                profile: rwnd_core::model::PlayerProfile {
                    id: i.to_string(),
                    display_name: i.to_string(),
                    level: 1,
                    rank_tier: rwnd_core::model::RankTier::Unknown,
                    ranked: Default::default(),
                    avatar_url: None,
                    leaderboard_pos: None,
                    rating_rp: None,
                    matches_played: 0,
                    wins: 0,
                    losses: 0,
                    kills: 0,
                    deaths: 0,
                    headshots: 0,
                    abandons: 0,
                    updated_at: 0,
                },
                side: if i < 5 {
                    TeamSide::Attack
                } else {
                    TeamSide::Defense
                },
                is_self: false,
                most_used_attacker: None,
                most_used_defender: None,
                stack_mates: vec![],
            });
        }
        board
    }
    #[test]
    fn refresh_error_keeps_result_until_explicit_ranks_request() {
        let (tx, requests) = mpsc::channel();
        let (out, rx) = mpsc::channel();
        let (_, frames) = mpsc::channel();
        let feed = Feed {
            tx,
            rx,
            generation: Arc::new(AtomicU64::new(0)),
            frames,
        };
        let mut state = UiState {
            lobby: Some(roster()),
            lookup: true,
            ..Default::default()
        };
        state.lobby.as_mut().unwrap().is_live = false;
        feed.poll(&mut state);
        let (version, request) = requests.recv().unwrap();
        assert!(matches!(request, Request::Search(_, _, _, Some((_, true)))));
        out.send((version, Update::Done(Some("unavailable".into()))))
            .unwrap();
        feed.poll(&mut state);
        assert_eq!(state.lobby.as_ref().unwrap().match_id, "match");
        state.lookup = true;
        feed.poll(&mut state);
        assert!(matches!(
            requests.recv().unwrap().1,
            Request::Search(_, _, _, Some((_, false)))
        ));
        state.leaderboard = true;
        state.lookup = true;
        feed.poll(&mut state);
        assert!(matches!(
            requests.recv().unwrap().1,
            Request::Search(_, _, true, None)
        ));
    }
    #[test]
    fn preview_pins_only_once() {
        let mut board = roster();
        let me = board.players[6].clone();
        let id = me.profile.id.clone();
        pin_player(&mut board, me);
        assert_eq!(board.players[0].profile.id, id);
        assert_eq!(
            board.players.iter().filter(|p| p.profile.id == id).count(),
            1
        );
        assert_eq!(
            (board.attackers().count(), board.defenders().count()),
            (5, 5)
        );
    }
    #[test]
    fn owner_frames_ignore_stale_rounds_and_keep_roster() {
        let (tx, requests) = mpsc::channel();
        let (_, rx) = mpsc::channel();
        let (input, frames) = mpsc::channel();
        let feed = Feed {
            tx,
            rx,
            generation: Arc::new(AtomicU64::new(0)),
            frames,
        };
        let mut state = UiState::default();
        let mut frame = MatchFrame {
            revision: 1,
            lobby: roster(),
            map: "Bank".into(),
            playlist: "Ranked".into(),
            rounds: vec![],
        };
        input.send(frame.clone()).expect("connected");
        frame.revision = 2;
        frame.rounds.push(TeamSide::Defense);
        input.send(frame.clone()).expect("connected");
        frame.revision = 1;
        frame.rounds.clear();
        input.send(frame).expect("connected");
        feed.poll(&mut state);
        assert_eq!(state.rounds, vec![TeamSide::Defense]);
        assert_eq!(requests.try_iter().count(), 1);
        assert_eq!(state.map, "Bank");
    }
}
