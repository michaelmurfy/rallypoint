//! The launcher's own Zero Hour lobby, carried as small JSON blobs between the players of a relay room
//! (`Agent::send_lobby` / `take_lobby`). Every player says `hello` about once a second. Anyone in the room can change
//! the setup (`state`): the newest change wins (`RoomSettings::rev`) and its author sends it again every second, so
//! late joiners get it; when the author leaves, the room master takes it over. A player can lock the setup to
//! themselves. Everything received comes from other players, so it is size-capped, parsed strictly and range-checked,
//! and a state is only taken from its own author. Start hands the room's setup to the engine (`launch_env`): the game
//! of whoever chose the map creates the LAN game (they surely have the map) and the others' games join it.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_BLOB: usize = 1024;
/// A player not heard from for this long has left.
pub const PEER_TIMEOUT_MS: u64 = 6000;
/// Presence names are shown as-is, so they are short.
const NAME_MAX: usize = 16;

/// One computer player in the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSeat {
    /// `easy`, `medium` or `brutal`, as the game names them.
    pub difficulty: String,
    /// A general internal name, or unset for random.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<u32>,
    /// 1-based start position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    /// The game's colour number (`generals::colors`), or unset for random.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
}

/// A person's own place: their choice alone, shown to everyone so nobody picks a start or colour someone has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
}

fn place_ok(p: &Place) -> bool {
    p.faction.as_ref().is_none_or(|f| f.chars().count() <= 64)
        && p.team.is_none_or(|t| t <= 3)
        && p.start.is_none_or(|s| (1..=8).contains(&s))
        && p.color.is_none_or(|c| c < 16)
}

/// The room's setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSettings {
    /// The map folder name, as in `mapview`.
    pub map: String,
    /// A map that ships with the game or mod, rather than one of the player's own.
    pub official: bool,
    /// The game id (`zh` or a catalog mod id) the map belongs to.
    pub game: String,
    /// The map's start positions, read from the file by the host, not the page.
    pub starts: u8,
    /// Starting cash, or unset for the game's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash: Option<u32>,
    /// Game speed in percent.
    pub speed: u32,
    /// Limit Superweapons: one of each superweapon per player.
    #[serde(default)]
    pub limit_superweapons: bool,
    #[serde(default)]
    pub ai: Vec<AiSeat>,
    /// Who chose the map (the last number of their room address): their game hosts. 0 means the room master.
    #[serde(default)]
    pub host: u8,
    /// Who locked the setup: while they are in the room, only they change it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<u8>,
    /// The host's game is open (`set_started`): who was in the room then. Only they may join it, and the setup stays
    /// as it is until the host's game closes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub started: Vec<u8>,
    /// `count << 8 | author`: one more than the last for every change, so the newest wins everywhere (on a tie, the
    /// higher address), and the low byte says who made it.
    #[serde(default)]
    pub rev: u32,
}

/// Who made this version of the setup.
fn author(r: &RoomSettings) -> u8 {
    r.rev as u8
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Msg {
    Hello {
        name: String,
        master: bool,
        #[serde(default)]
        place: Place,
        /// This player's game is in a match (`Agent::in_game`): the room's setup waits until it ends.
        #[serde(default)]
        playing: bool,
    },
    State(RoomSettings),
}

/// A name as shown: no control characters, at most [`NAME_MAX`] characters.
fn clean_name(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Display strings from other players: no control characters.
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn settings_ok(r: &RoomSettings) -> bool {
    if r.map.is_empty() || r.map.chars().count() > 64 || !crate::maporg::is_safe_name(&r.map) {
        return false;
    }
    if r.game.is_empty() || r.game.chars().count() > 32 {
        return false;
    }
    if !(2..=8).contains(&r.starts) {
        return false;
    }
    if r.cash.is_some_and(|c| !(1000..=1_000_000).contains(&c)) {
        return false;
    }
    if !(50..=200).contains(&r.speed) {
        return false;
    }
    if r.ai.len() > 7 || r.started.len() > 8 || r.started.contains(&0) {
        return false;
    }
    let (mut starts, mut colors) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    r.ai.iter().all(|a| {
        ["easy", "medium", "brutal"].contains(&a.difficulty.as_str())
            && a.faction.as_ref().is_none_or(|f| f.chars().count() <= 64)
            && a.team.is_none_or(|t| t <= 3)
            && a.start
                .is_none_or(|s| (1..=8).contains(&s) && starts.insert(s))
            && a.color.is_none_or(|c| c < 16 && colors.insert(c))
    })
}

/// A blob for `send_lobby`; an error if it would not fit.
pub fn encode(m: &Msg) -> Result<Vec<u8>, String> {
    let b = serde_json::to_vec(m).map_err(|e| e.to_string())?;
    if b.len() > MAX_BLOB {
        return Err(
            "The game setup is too big to send (try a map with a shorter folder name)".into(),
        );
    }
    Ok(b)
}

/// A received blob, checked. Names come back cleaned.
pub fn decode(b: &[u8]) -> Option<Msg> {
    if b.len() > MAX_BLOB {
        return None;
    }
    match serde_json::from_slice(b).ok()? {
        Msg::Hello {
            name,
            master,
            place,
            playing,
        } => Some(Msg::Hello {
            name: clean_name(&name),
            master,
            // a place out of range is no choice at all, not a reason to drop the player
            place: Some(Place {
                faction: place.faction.as_ref().map(|f| clean(f)),
                ..place
            })
            .filter(place_ok)
            .unwrap_or_default(),
            playing,
        }),
        Msg::State(r) => {
            let game = clean(&r.game);
            let ai =
                r.ai.iter()
                    .map(|a| AiSeat {
                        difficulty: clean(&a.difficulty),
                        faction: a.faction.as_ref().map(|f| clean(f)),
                        ..a.clone()
                    })
                    .collect();
            let r = RoomSettings { game, ai, ..r };
            settings_ok(&r).then_some(Msg::State(r))
        }
    }
}

#[derive(Debug, Clone)]
struct Peer {
    name: String,
    master: bool,
    place: Place,
    playing: bool,
    heard_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerView {
    pub name: String,
    pub host: bool,
    pub me: bool,
    pub place: Place,
    /// In a match right now.
    pub playing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LobbyView {
    /// This player's game hosts the room's game.
    pub am_host: bool,
    /// This player may change the setup: no game is running and nobody else has locked it.
    pub can_edit: bool,
    /// The name of whoever locked the setup, while they are here.
    pub locked_by: Option<String>,
    pub lock_mine: bool,
    /// The host may lock the setup now.
    pub can_lock: bool,
    /// The host's name while their game is open (`set_started`).
    pub started_by: Option<String>,
    /// The host's game started without this player, who may not join it.
    pub left_out: bool,
    pub settings: Option<RoomSettings>,
    pub players: Vec<PlayerView>,
}

#[derive(Debug, Default)]
pub struct Lobby {
    me: u8,
    name: String,
    /// What the relay said about this player (`None`: an older server, so the lowest address hosts).
    master: Option<bool>,
    peers: BTreeMap<u8, Peer>,
    settings: Option<RoomSettings>,
    /// This player's own place, as everyone sees it and as Start plays it.
    place: Place,
    /// This player's game is in a match (`set_playing`).
    playing: bool,
}

impl Lobby {
    /// Who this player is, from the agent: the last octet of its room address, its name, and whether it is the master.
    /// A new address (rejoined) starts the lobby over.
    pub fn set_self(&mut self, me: u8, name: &str, master: Option<bool>) {
        if me != self.me {
            *self = Lobby::default();
            self.me = me;
        }
        self.name = clean_name(name);
        self.master = master;
    }

    /// Whether this player's game is in a match, from the agent (`Agent::in_game`).
    pub fn set_playing(&mut self, on: bool) {
        self.playing = on;
    }

    /// Someone here is in a match: the setup it was started with stays as it is until the match ends (or they leave).
    fn match_running(&self) -> bool {
        self.playing || self.peers.values().any(|p| p.playing)
    }

    fn present(&self, id: u8) -> bool {
        id == self.me || self.peers.contains_key(&id)
    }

    fn name_of(&self, id: u8) -> String {
        if id == self.me {
            return self.name.clone();
        }
        self.peers
            .get(&id)
            .map_or_else(String::new, |p| p.name.clone())
    }

    /// The room master, or without one (an older relay) the lowest address.
    fn master(&self) -> u8 {
        if self.master == Some(true) {
            return self.me;
        }
        if let Some((id, _)) = self.peers.iter().find(|(_, p)| p.master) {
            return *id;
        }
        self.peers
            .keys()
            .copied()
            .chain([self.me])
            .min()
            .unwrap_or(self.me)
    }

    /// Whose game hosts the room's game: whoever chose the map, while they are here, else the room master.
    pub fn host(&self) -> u8 {
        match &self.settings {
            Some(r) if r.host != 0 && self.present(r.host) => r.host,
            _ => self.master(),
        }
    }

    /// Who holds the lock, while they are here.
    fn locker(&self) -> Option<u8> {
        self.settings
            .as_ref()
            .and_then(|r| r.lock)
            .filter(|l| self.present(*l))
    }

    /// The host's game is open: whoever was here then may join it, nobody changes the setup.
    fn started(&self) -> Option<&[u8]> {
        self.settings.as_ref().map(|r| r.started.as_slice()).filter(|s| !s.is_empty())
    }

    fn locked_out(&self) -> Result<(), String> {
        if self.match_running() {
            return Err("A game is running: the setup opens again when it ends".into());
        }
        if self.started().is_some() {
            return Err(format!("{} has started the game", self.name_of(self.host())));
        }
        match self.locker() {
            Some(l) if l != self.me => Err(format!("{} has locked the game", self.name_of(l))),
            _ => Ok(()),
        }
    }

    pub fn is_host(&self) -> bool {
        self.host() == self.me
    }

    pub fn receive(&mut self, now_ms: u64, from: u8, blob: &[u8]) {
        if from == self.me || from == 0 {
            return;
        }
        let Some(m) = decode(blob) else { return };
        match m {
            Msg::Hello {
                name,
                master,
                place,
                playing,
            } => {
                let p = self.peers.entry(from).or_insert(Peer {
                    name: String::new(),
                    master: false,
                    place: Place::default(),
                    playing: false,
                    heard_ms: now_ms,
                });
                (p.name, p.master, p.place, p.playing, p.heard_ms) =
                    (name, master, place, playing, now_ms);
            }
            Msg::State(r) => {
                // newer than ours, and not a leap no edit makes (which would leave nobody able to win)
                let newer = self
                    .settings
                    .as_ref()
                    .is_none_or(|c| r.rev > c.rev && r.rev >> 8 <= (c.rev >> 8) + 64);
                let allowed = self.locker().is_none_or(|l| l == from);
                // only the host's own launcher says its game has started
                let start_ok = r.started.is_empty() || r.host == from;
                if author(&r) == from && r.lock.is_none_or(|l| l == from) && newer && allowed && start_ok {
                    self.settings = Some(r);
                }
            }
        }
    }

    pub fn prune(&mut self, now_ms: u64) {
        self.peers
            .retain(|_, p| now_ms.saturating_sub(p.heard_ms) < PEER_TIMEOUT_MS);
    }

    /// A change by this player: the next revision, signed with its address.
    fn change(&mut self, r: RoomSettings) {
        let count = self.settings.as_ref().map_or(0, |c| c.rev >> 8) + 1;
        self.settings = Some(RoomSettings {
            rev: (count & 0xFF_FFFF) << 8 | self.me as u32,
            ..r
        });
    }

    /// This player's choice of map and options (the starts come from its own copy of the map file). Choosing the map
    /// makes this player's game the host; the lock stays only if it is this player's.
    pub fn set_settings(&mut self, r: RoomSettings) -> Result<(), String> {
        self.locked_out()?;
        let cur = self.settings.clone();
        let host = match &cur {
            Some(c) if c.map == r.map && c.official == r.official => c.host,
            _ => self.me,
        };
        let lock = cur.as_ref().and_then(|c| c.lock).filter(|l| *l == self.me);
        let r = RoomSettings { host, lock, ..r };
        decode(&encode(&Msg::State(r.clone()))?).ok_or("Those settings are out of range")?;
        if cur.is_some_and(|c| {
            RoomSettings {
                rev: c.rev,
                ..r.clone()
            } == c
        }) {
            return Ok(());
        }
        self.change(r);
        Ok(())
    }

    /// Lock the setup to this player, or let everyone change it again. The host's alone.
    pub fn set_lock(&mut self, on: bool) -> Result<(), String> {
        self.locked_out()?;
        if !self.is_host() {
            return Err("Only the host can lock the setup".into());
        }
        let cur = self.settings.clone().ok_or("Choose a map first")?;
        let lock = on.then_some(self.me);
        if cur.lock != lock {
            self.change(RoomSettings { lock, ..cur });
        }
        Ok(())
    }

    /// Make this player's game the host, for when someone else chose the map first. Not while the setup is locked.
    pub fn take_host(&mut self) -> Result<(), String> {
        self.locked_out()?;
        let cur = self.settings.clone().ok_or("Choose a map first")?;
        if !self.is_host() {
            self.change(RoomSettings { host: self.me, lock: None, ..cur });
        }
        Ok(())
    }

    /// The host's game opened (`on`) or closed: while it is open the setup is fixed and only the players here now may
    /// join. Does nothing for anyone but the host.
    pub fn set_started(&mut self, on: bool) {
        let Some(cur) = self.settings.clone().filter(|_| self.is_host()) else { return };
        let started: Vec<u8> = if on {
            std::iter::once(self.me).chain(self.peers.keys().copied()).collect()
        } else {
            vec![]
        };
        if cur.started != started {
            self.change(RoomSettings { host: self.me, started, ..cur });
        }
    }

    /// What to send this time round.
    pub fn outgoing(&mut self) -> Vec<Vec<u8>> {
        let mut out = vec![Msg::Hello {
            name: self.name.clone(),
            master: self.master == Some(true),
            place: self.place.clone(),
            playing: self.playing,
        }];
        // the author of a setup who has left can't send it to players who join later: the master takes it over
        if let Some(r) = self.settings.clone() {
            if !self.present(author(&r)) && self.master() == self.me {
                let lock = r.lock.filter(|l| *l == self.me);
                // a host who left took their game with them
                let started = if self.present(r.host) { r.started.clone() } else { vec![] };
                self.change(RoomSettings { lock, started, ..r });
            }
        }
        out.extend(
            self.settings
                .clone()
                .filter(|r| author(r) == self.me)
                .map(Msg::State),
        );
        out.iter().filter_map(|m| encode(m).ok()).collect()
    }

    /// This player's general, team, start and colour. Theirs alone, so the lock does not cover it.
    pub fn set_place(&mut self, p: Place) -> Result<(), String> {
        if !place_ok(&p) {
            return Err("That place is out of range".into());
        }
        self.place = p;
        Ok(())
    }

    /// The engine's side of Start (patches 0125, 0126): the host's game (`host`) creates the LAN game with the room's map,
    /// cash, superweapon limit and computer players; the others' games join the host's (`vip` is this player's room
    /// address, the host's shares its first three numbers). Starting is the players': guests Accept, the host presses Start.
    /// This player's own place is `set_place`'s. Computer players that would take someone's place are left out, from the
    /// last, and a start or colour a person has chosen is the person's.
    pub fn launch_env(
        &self,
        vip: [u8; 4],
        generals: &[crate::generals::General],
    ) -> Result<Vec<(String, String)>, String> {
        let r = self
            .settings
            .as_ref()
            .ok_or("Nobody has chosen a map yet")?;
        if self.started().is_some_and(|s| !s.contains(&self.me)) {
            return Err(format!("{} started the game before you came", self.name_of(self.host())));
        }
        let people = 1 + self.peers.len();
        let p = &self.place;
        let me = crate::launch::SlotSpec {
            kind: "player".into(),
            difficulty: None,
            faction: p.faction.clone(),
            team: p.team,
            start: p.start,
            color: p.color,
        };
        let places: Vec<&Place> = std::iter::once(p)
            .chain(self.peers.values().map(|q| &q.place))
            .collect();
        let var = |k: &str, v: String| (k.to_string(), v);
        if !self.is_host() {
            let [a, b, c, _] = vip;
            return Ok(vec![
                var("GEN_AUTO_LAN", "join".into()),
                var("GEN_AUTO_LAN_HOST", format!("{a}.{b}.{c}.{}", self.host())),
                var(
                    "GEN_AUTO_SLOTS",
                    crate::launch::slots_table(&[me], generals)?,
                ),
            ]);
        }
        if people > r.starts as usize {
            return Err(format!(
                "{people} people are in the room and {} is for {}",
                r.map, r.starts
            ));
        }
        let ai =
            r.ai.iter()
                .take(r.starts as usize - people)
                .map(|a| crate::launch::SlotSpec {
                    kind: "ai".into(),
                    difficulty: Some(a.difficulty.clone()),
                    faction: a.faction.clone(),
                    team: a.team,
                    start: a
                        .start
                        .filter(|s| !places.iter().any(|q| q.start == Some(*s))),
                    color: a
                        .color
                        .filter(|c| !places.iter().any(|q| q.color == Some(*c))),
                });
        let table: Vec<_> = std::iter::once(me).chain(ai).collect();
        let mut env = vec![
            var("GEN_AUTO_LAN", "host".into()),
            var("GEN_AUTO_MAP", r.map.clone()),
            var(
                "GEN_AUTO_SLOTS",
                crate::launch::slots_table(&table, generals)?,
            ),
        ];
        env.extend(r.cash.map(|c| var("GEN_AUTO_CASH", c.to_string())));
        if r.limit_superweapons {
            env.push(var("GEN_AUTO_LIMIT_SUPERWEAPONS", "1".into()));
        }
        Ok(env)
    }

    pub fn view(&mut self) -> LobbyView {
        let host = self.host();
        // This player first, then the others by address (peers iterate in octet order).
        let players: Vec<PlayerView> = std::iter::once(PlayerView {
            name: self.name.clone(),
            host: host == self.me,
            me: true,
            place: self.place.clone(),
            playing: self.playing,
        })
        .chain(self.peers.iter().map(|(id, p)| PlayerView {
            name: p.name.clone(),
            host: host == *id,
            me: false,
            place: p.place.clone(),
            playing: p.playing,
        }))
        .collect();
        let locker = self.locker();
        let can_edit = self.locked_out().is_ok();
        LobbyView {
            am_host: host == self.me,
            can_edit,
            can_lock: can_edit && host == self.me && self.settings.is_some(),
            started_by: self.started().map(|_| self.name_of(host)),
            left_out: self.started().is_some_and(|s| !s.contains(&self.me)),
            locked_by: locker.map(|l| self.name_of(l)),
            lock_mine: locker == Some(self.me),
            settings: self.settings.clone(),
            players,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blob(m: &Msg) -> Vec<u8> {
        encode(m).unwrap()
    }
    fn settings() -> RoomSettings {
        RoomSettings {
            map: "Tournament Desert".into(),
            official: true,
            game: "zh".into(),
            starts: 4,
            cash: Some(10000),
            speed: 100,
            limit_superweapons: false,
            ai: vec![AiSeat {
                difficulty: "medium".into(),
                faction: None,
                team: None,
                start: None,
                color: None,
            }],
            host: 0,
            lock: None,
            started: vec![],
            rev: 0,
        }
    }
    /// Everyone tells everyone else what they have to say, `n` times.
    fn talk(ls: &mut [&mut Lobby], n: usize) {
        for _ in 0..n {
            let said: Vec<(u8, Vec<Vec<u8>>)> =
                ls.iter_mut().map(|l| (l.me, l.outgoing())).collect();
            for l in ls.iter_mut() {
                for (from, blobs) in &said {
                    for b in blobs {
                        l.receive(0, *from, b);
                    }
                }
            }
        }
    }
    fn map_of(l: &mut Lobby) -> String {
        l.view().settings.map(|r| r.map).unwrap_or_default()
    }

    #[test]
    fn messages_round_trip_and_bad_ones_are_dropped() {
        for m in [
            Msg::Hello {
                name: "Ann".into(),
                master: true,
                place: Place::default(),
                playing: false,
            },
            Msg::State(settings()),
        ] {
            assert_eq!(decode(&blob(&m)), Some(m));
        }
        assert_eq!(
            String::from_utf8(blob(&Msg::Hello {
                name: "Ann".into(),
                master: true,
                place: Place::default(),
                playing: false,
            }))
            .unwrap(),
            r#"{"t":"hello","name":"Ann","master":true,"place":{},"playing":false}"#
        );
        assert_eq!(
            decode(b"{\"t\":\"hello\",\"name\":\"[x]=y;\\u0007\",\"master\":false}"),
            Some(Msg::Hello {
                name: "[x]=y;".into(),
                master: false,
                place: Place::default(),
                playing: false,
            })
        );
        assert_eq!(
            decode(br#"{"t":"hello","name":"Ann","master":false,"place":{"start":9,"color":1}}"#),
            Some(Msg::Hello {
                name: "Ann".into(),
                master: false,
                place: Place::default(),
                playing: false,
            }),
            "a place out of range is no choice, and the player is still here"
        );
        assert_eq!(
            decode(br#"{"t":"hello","name":"0123456789abcdefg","master":false}"#).unwrap(),
            Msg::Hello {
                name: "0123456789abcdef".into(),
                master: false,
                place: Place::default(),
                playing: false,
            }
        );
        for bad in [
            &br#"{"t":"state","map":"","official":true,"game":"zh","starts":4,"speed":100,"ai":[]}"#[..],
            br#"{"t":"state","map":"x","official":true,"game":"","starts":4,"speed":100,"ai":[]}"#,
            br#"{"t":"state","map":"../x","official":true,"game":"zh","starts":4,"speed":100,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":1,"speed":100,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":9,"speed":100,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"cash":999,"speed":100,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"cash":1000001,"speed":100,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":49,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":201,"ai":[]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":100,"ai":[{"difficulty":"hard"}]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":100,"ai":[{"difficulty":"easy","team":4}]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":100,"ai":[{"difficulty":"easy","start":0}]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":100,"ai":[{"difficulty":"easy","start":9}]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":100,"ai":[{"difficulty":"easy","start":2},{"difficulty":"easy","start":2}]}"#,
            br#"{"t":"state","map":"x","official":true,"game":"zh","starts":4,"speed":100,"ai":[{"difficulty":"easy"},{"difficulty":"easy"},{"difficulty":"easy"},{"difficulty":"easy"},{"difficulty":"easy"},{"difficulty":"easy"},{"difficulty":"easy"},{"difficulty":"easy"}]}"#,
            br#"{"t":"ready"}"#,
            br#"{"t":"nope"}"#,
            b"not json",
        ] {
            assert_eq!(decode(bad), None, "{}", String::from_utf8_lossy(bad));
        }
        let mut big = br#"{"t":"hello","master":false,"name":""#.to_vec();
        big.extend(vec![b'a'; MAX_BLOB]);
        big.extend(br#""}"#);
        assert_eq!(decode(&big), None);
        // 65-char map and 33-char game are dropped; control chars are cleaned from display strings.
        let long_map = "m".repeat(65);
        assert_eq!(decode(format!(r#"{{"t":"state","map":"{long_map}","official":false,"game":"zh","starts":4,"speed":100,"ai":[]}}"#).as_bytes()), None);
        let long_game = "g".repeat(33);
        assert_eq!(decode(format!(r#"{{"t":"state","map":"x","official":false,"game":"{long_game}","starts":4,"speed":100,"ai":[]}}"#).as_bytes()), None);
        let Msg::State(r) = decode(b"{\"t\":\"state\",\"map\":\"x\",\"official\":false,\"game\":\"\\u0007zh\",\"starts\":4,\"speed\":100,\"ai\":[{\"difficulty\":\"easy\\u0007\",\"faction\":\"USA\\u0007\"}]}").unwrap() else {
            panic!("state")
        };
        assert_eq!(
            (
                r.game.as_str(),
                r.ai[0].difficulty.as_str(),
                r.ai[0].faction.as_deref()
            ),
            ("zh", "easy", Some("USA"))
        );
    }

    #[test]
    fn anyone_changes_the_room_until_someone_locks_it() {
        let (mut a, mut b, mut c) = (Lobby::default(), Lobby::default(), Lobby::default());
        a.set_self(1, "Ann", Some(true));
        b.set_self(2, "Bob", Some(false));
        c.set_self(3, "Cy", Some(false));
        b.set_settings(settings()).unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert_eq!(map_of(&mut a), "Tournament Desert");
        assert_eq!((a.host(), c.host()), (2, 2), "whoever chose the map hosts");
        // another player's change wins and keeps the host, as long as the map stays
        c.set_settings(RoomSettings {
            cash: Some(20000),
            ..settings()
        })
        .unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert_eq!(
            (b.view().settings.unwrap().cash, a.host()),
            (Some(20000), 2)
        );
        // sending the same settings again changes nothing
        let rev = a.view().settings.unwrap().rev;
        c.set_settings(RoomSettings {
            cash: Some(20000),
            ..settings()
        })
        .unwrap();
        assert_eq!(c.view().settings.unwrap().rev, rev);
        // only the host locks: Ann takes the game over from Bob first
        assert!(!a.view().can_lock && b.view().can_lock);
        assert_eq!(a.set_lock(true).unwrap_err(), "Only the host can lock the setup");
        a.take_host().unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert_eq!((b.host(), c.host(), map_of(&mut c)), (1, 1, "Tournament Desert".into()));
        // Ann locks it: only she changes it now, and a state forged in her name or with her lock is ignored
        a.set_lock(true).unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert!(b.take_host().is_err(), "a locked game can't be taken over");
        let v = b.view();
        assert!(!v.can_edit && !v.lock_mine && v.locked_by.as_deref() == Some("Ann"));
        assert!(a.view().lock_mine && a.view().can_edit);
        assert_eq!(
            b.set_settings(settings()).unwrap_err(),
            "Ann has locked the game"
        );
        assert!(b.set_lock(false).is_err());
        let mut forged = b.view().settings.unwrap();
        forged.map = "Forged".into();
        forged.rev += 1 << 8;
        a.receive(0, 2, &blob(&Msg::State(forged.clone())));
        forged.rev = (forged.rev & !0xFF) | 2;
        forged.lock = None;
        c.receive(0, 2, &blob(&Msg::State(forged)));
        assert_eq!(
            (map_of(&mut a), map_of(&mut c)),
            ("Tournament Desert".into(), "Tournament Desert".into())
        );
        // a choice of map by Ann makes her the host; unlocked, anyone can change it again
        a.set_settings(RoomSettings {
            map: "Flash Fire".into(),
            ..settings()
        })
        .unwrap();
        a.set_lock(false).unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert_eq!((c.host(), map_of(&mut c)), (1, "Flash Fire".into()));
        assert!(b.view().can_edit);
        // a lock whose holder left is no lock
        a.set_lock(true).unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 1);
        b.prune(PEER_TIMEOUT_MS + 1);
        assert!(b.view().can_edit && b.view().locked_by.is_none());
    }

    #[test]
    fn a_started_game_is_fixed_and_closed_to_newcomers() {
        let (mut a, mut b, mut c) = (Lobby::default(), Lobby::default(), Lobby::default());
        a.set_self(1, "Ann", Some(true));
        b.set_self(2, "Bob", Some(false));
        c.set_self(3, "Cy", Some(false));
        a.set_settings(settings()).unwrap();
        talk(&mut [&mut a, &mut b], 2);
        // a guest's word that the game started is ignored; the host's is heard
        b.set_started(true);
        assert!(b.view().started_by.is_none());
        a.set_started(true);
        talk(&mut [&mut a, &mut b], 2);
        let v = b.view();
        assert_eq!(v.started_by.as_deref(), Some("Ann"));
        assert!(!v.can_edit && !v.left_out && !a.view().can_lock);
        assert_eq!(b.set_settings(settings()).unwrap_err(), "Ann has started the game");
        assert!(b.take_host().is_err());
        assert!(b.launch_env([10, 77, 0, 2], &[]).is_ok());
        // Cy comes later: he sees it and can't join it
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert!(c.view().left_out);
        assert_eq!(c.launch_env([10, 77, 0, 3], &[]).unwrap_err(), "Ann started the game before you came");
        // the host's game closes: the room opens again
        a.set_started(false);
        talk(&mut [&mut a, &mut b, &mut c], 2);
        assert!(c.view().can_edit && !c.view().left_out && c.view().started_by.is_none());
        // a host who leaves takes their started game with them
        a.set_started(true);
        talk(&mut [&mut a, &mut b, &mut c], 2);
        b.prune(PEER_TIMEOUT_MS + 1);
        c.prune(PEER_TIMEOUT_MS + 1);
        talk(&mut [&mut b, &mut c], 2);
        assert!(c.view().started_by.is_none() && c.view().can_edit);
    }

    #[test]
    fn a_running_game_locks_the_setup_until_it_ends() {
        let (mut a, mut b) = (Lobby::default(), Lobby::default());
        a.set_self(1, "Ann", Some(true));
        b.set_self(2, "Bob", Some(false));
        a.set_settings(settings()).unwrap();
        talk(&mut [&mut a, &mut b], 2);
        // Ann's game is in a match: nobody changes the setup, Ann included, and everyone sees who is playing
        a.set_playing(true);
        talk(&mut [&mut a, &mut b], 1);
        let v = b.view();
        assert!(!v.can_edit && !a.view().can_edit);
        assert!(v.players.iter().any(|p| p.name == "Ann" && p.playing));
        let richer = RoomSettings {
            cash: Some(20000),
            ..settings()
        };
        assert_eq!(
            b.set_settings(richer.clone()).unwrap_err(),
            "A game is running: the setup opens again when it ends"
        );
        assert!(a.set_settings(richer.clone()).is_err() && b.set_lock(true).is_err());
        // the match ended: the setup is open again
        a.set_playing(false);
        talk(&mut [&mut a, &mut b], 1);
        assert!(b.view().can_edit);
        b.set_settings(richer).unwrap();
        // a player who leaves mid-match does not keep the setup shut
        a.set_playing(true);
        talk(&mut [&mut a, &mut b], 1);
        b.prune(PEER_TIMEOUT_MS + 1);
        assert!(b.view().can_edit);
    }

    #[test]
    fn simultaneous_changes_settle_on_one_and_the_setup_outlives_its_author() {
        let (mut a, mut b, mut c) = (Lobby::default(), Lobby::default(), Lobby::default());
        a.set_self(1, "Ann", Some(true));
        b.set_self(2, "Bob", Some(false));
        c.set_self(3, "Cy", Some(false));
        a.set_settings(settings()).unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        b.set_settings(RoomSettings {
            cash: Some(5000),
            ..settings()
        })
        .unwrap();
        c.set_settings(RoomSettings {
            cash: Some(50000),
            ..settings()
        })
        .unwrap();
        talk(&mut [&mut a, &mut b, &mut c], 2);
        let cash = |l: &mut Lobby| l.view().settings.unwrap().cash;
        assert_eq!(
            (cash(&mut a), cash(&mut b), cash(&mut c)),
            (Some(50000), Some(50000), Some(50000)),
            "the higher address wins a tie"
        );
        // Cy, its author, leaves: Ann (the master) takes it over, so Dee, who comes later, still gets it
        let mut d = Lobby::default();
        d.set_self(4, "Dee", Some(false));
        a.prune(PEER_TIMEOUT_MS + 1);
        talk(&mut [&mut a, &mut b, &mut d], 2);
        assert_eq!(author(&a.view().settings.unwrap()), 1);
        assert_eq!(cash(&mut d), Some(50000));
        // a leap far ahead of any edit is ignored
        let mut leap = a.view().settings.unwrap();
        leap.rev = 0xFFFF_FF00 | 2;
        leap.cash = Some(1000);
        d.receive(0, 2, &blob(&Msg::State(leap)));
        assert_eq!(cash(&mut d), Some(50000));
    }

    #[test]
    fn without_a_master_the_lowest_address_hosts_and_silent_players_leave() {
        let mut b = Lobby::default();
        b.set_self(5, "Bob", None);
        assert!(b.is_host());
        b.receive(
            0,
            3,
            &blob(&Msg::Hello {
                name: "Ann".into(),
                master: false,
                place: Place::default(),
                playing: false,
            }),
        );
        assert_eq!(b.host(), 3);
        b.prune(PEER_TIMEOUT_MS + 1);
        assert!(b.is_host() && b.view().players.len() == 1);
        let mut c = Lobby::default();
        c.set_self(5, "Bob", None);
        c.receive(
            0,
            3,
            &blob(&Msg::State(RoomSettings {
                starts: 9,
                ..settings()
            })),
        );
        assert!(c.view().settings.is_none(), "out-of-range state dropped");
    }

    #[test]
    fn start_hosts_or_joins_the_rooms_game() {
        let gens = [crate::generals::General {
            id: "FactionUSA".into(),
            name: "USA".into(),
        }];
        let you = |faction: Option<&str>, team| Place {
            faction: faction.map(String::from),
            team,
            ..Place::default()
        };
        let (mut a, mut b) = (Lobby::default(), Lobby::default());
        a.set_self(1, "Ann", Some(true));
        b.set_self(2, "Bob", Some(false));
        assert!(a.launch_env([10, 77, 0, 1], &gens).is_err(), "no map yet");
        // a 4-start map with three computer players: two people leave room for two
        let mut r = settings();
        r.ai = vec![
            r.ai[0].clone(),
            AiSeat {
                difficulty: "brutal".into(),
                faction: Some("FactionUSA".into()),
                team: Some(1),
                start: Some(3),
                color: Some(2),
            },
            r.ai[0].clone(),
        ];
        a.set_settings(r).unwrap();
        for m in a.outgoing() {
            b.receive(0, 1, &m);
        }
        for m in b.outgoing() {
            a.receive(0, 2, &m);
        }
        let env = |l: &mut Lobby, y| {
            l.set_place(y).unwrap();
            l.launch_env([10, 77, 0, l.me], &gens)
                .unwrap()
                .into_iter()
                .collect::<BTreeMap<_, _>>()
        };
        let host = env(&mut a, you(Some("FactionUSA"), Some(0)));
        assert_eq!(host["GEN_AUTO_LAN"], "host");
        assert_eq!(host["GEN_AUTO_MAP"], "Tournament Desert");
        assert!(
            !host.contains_key("GEN_AUTO_LIMIT_SUPERWEAPONS"),
            "superweapons are not limited unless the room says so"
        );
        assert_eq!(host["GEN_AUTO_CASH"], "10000");
        assert_eq!(
            host["GEN_AUTO_SLOTS"],
            "player,FactionUSA,0,0;ai,medium,random,-1,0;ai,brutal,FactionUSA,1,3,2"
        );
        let guest = env(&mut b, you(None, Some(2)));
        assert_eq!(guest["GEN_AUTO_LAN"], "join");
        assert_eq!(guest["GEN_AUTO_LAN_HOST"], "10.77.0.1");
        assert_eq!(guest["GEN_AUTO_SLOTS"], "player,random,2,0");
        assert!(
            !guest.contains_key("GEN_AUTO_MAP"),
            "the host's game says the map"
        );
        // a general the game doesn't have is refused
        b.set_place(you(Some("FactionNope"), None)).unwrap();
        assert!(b.launch_env([10, 77, 0, 2], &gens).is_err());
        // everyone sees each person's place; a start or colour a person has chosen is theirs, not a computer player's
        let bob = Place {
            start: Some(3),
            color: Some(2),
            ..Place::default()
        };
        assert!(b
            .set_place(Place {
                color: Some(16),
                ..bob.clone()
            })
            .is_err());
        b.set_place(bob.clone()).unwrap();
        for m in b.outgoing() {
            a.receive(0, 2, &m);
        }
        assert_eq!(a.view().players[1].place, bob);
        assert_eq!(
            env(&mut a, you(None, None))["GEN_AUTO_SLOTS"],
            "player,random,-1,0;ai,medium,random,-1,0;ai,brutal,FactionUSA,1,0"
        );
        assert_eq!(env(&mut b, bob)["GEN_AUTO_SLOTS"], "player,random,-1,3,2");
        // Limit Superweapons reaches the host's game, and the guests through it
        let mut r = a.view().settings.unwrap();
        r.limit_superweapons = true;
        a.set_settings(r).unwrap();
        for m in a.outgoing() {
            b.receive(0, 1, &m);
        }
        assert!(b.view().settings.unwrap().limit_superweapons);
        assert_eq!(
            env(&mut a, you(None, None))["GEN_AUTO_LIMIT_SUPERWEAPONS"],
            "1"
        );
        assert!(!env(&mut b, you(None, None)).contains_key("GEN_AUTO_LIMIT_SUPERWEAPONS"));
    }
}
