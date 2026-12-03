//! The launcher's own Zero Hour lobby, carried as small JSON blobs between the players of a relay room
//! (`Agent::send_lobby` / `take_lobby`). Every player says `hello` about once a second; the host (the room master)
//! also sends the room's `state`. Everything received comes from other players, so it is size-capped, parsed
//! strictly and range-checked, and only the host is heard on the room's settings. There is no ready or start in
//! v1: humans place themselves in the LAN lobby of the game itself.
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
}

/// What the host chose for the room.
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
    #[serde(default)]
    pub ai: Vec<AiSeat>,
    /// Changes with every change the host makes; its address is in the top byte, so a new host never reuses one.
    #[serde(default)]
    pub rev: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Msg {
    Hello { name: String, master: bool },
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
    if r.ai.len() > 7 {
        return false;
    }
    let mut starts = std::collections::BTreeSet::new();
    r.ai.iter().all(|a| {
        ["easy", "medium", "brutal"].contains(&a.difficulty.as_str())
            && a.faction.as_ref().is_none_or(|f| f.chars().count() <= 64)
            && a.team.is_none_or(|t| t <= 3)
            && a.start
                .is_none_or(|s| (1..=8).contains(&s) && starts.insert(s))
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
        Msg::Hello { name, master } => Some(Msg::Hello {
            name: clean_name(&name),
            master,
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
    heard_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerView {
    pub name: String,
    pub host: bool,
    pub me: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LobbyView {
    pub am_host: bool,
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
    /// The settings and who sent them (this player when hosting).
    settings: Option<(u8, RoomSettings)>,
    /// The host's count of its own changes, for `RoomSettings::rev`.
    changes: u32,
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

    pub fn host(&self) -> u8 {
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

    pub fn is_host(&self) -> bool {
        self.host() == self.me
    }

    pub fn receive(&mut self, now_ms: u64, from: u8, blob: &[u8]) {
        if from == self.me || from == 0 {
            return;
        }
        let Some(m) = decode(blob) else { return };
        match m {
            Msg::Hello { name, master } => {
                let p = self.peers.entry(from).or_insert(Peer {
                    name: String::new(),
                    master: false,
                    heard_ms: now_ms,
                });
                (p.name, p.master, p.heard_ms) = (name, master, now_ms);
            }
            Msg::State(r) if from == self.host() => {
                self.settings = Some((from, r));
            }
            _ => {}
        }
    }

    pub fn prune(&mut self, now_ms: u64) {
        self.peers
            .retain(|_, p| now_ms.saturating_sub(p.heard_ms) < PEER_TIMEOUT_MS);
    }

    /// The host changed something.
    fn bump(&mut self) {
        let me = self.me;
        if let Some((_, r)) = self.settings.as_mut().filter(|(from, _)| *from == me) {
            self.changes = self.changes.wrapping_add(1) & 0xFF_FFFF;
            r.rev = (me as u32) << 24 | self.changes;
        }
    }

    /// The host's choice of map and options (the starts come from the host's own copy of the map file).
    pub fn set_settings(&mut self, r: RoomSettings) -> Result<(), String> {
        if !self.is_host() {
            return Err("Only the host chooses the map and options".into());
        }
        let b = encode(&Msg::State(r.clone()))?;
        decode(&b).ok_or("Those settings are out of range")?;
        let cur = self.current_settings();
        let rev = cur.map_or(0, |c| c.rev);
        let same = cur.is_some_and(|c| RoomSettings { rev, ..r.clone() } == *c);
        self.settings = Some((self.me, RoomSettings { rev, ..r }));
        if !same {
            self.bump();
        }
        Ok(())
    }

    fn current_settings(&self) -> Option<&RoomSettings> {
        self.settings
            .as_ref()
            .filter(|(from, _)| *from == self.host())
            .map(|(_, r)| r)
    }

    /// What to send this time round.
    pub fn outgoing(&mut self) -> Vec<Vec<u8>> {
        let mut out = vec![Msg::Hello {
            name: self.name.clone(),
            master: self.master == Some(true),
        }];
        if self.is_host() {
            out.extend(self.current_settings().cloned().map(Msg::State));
        }
        out.iter().filter_map(|m| encode(m).ok()).collect()
    }

    pub fn view(&mut self) -> LobbyView {
        let host = self.host();
        // This player first, then the others by address (peers iterate in octet order).
        let players: Vec<PlayerView> = std::iter::once(PlayerView {
            name: self.name.clone(),
            host: host == self.me,
            me: true,
        })
        .chain(self.peers.iter().map(|(id, p)| PlayerView {
            name: p.name.clone(),
            host: host == *id,
            me: false,
        }))
        .collect();
        LobbyView {
            am_host: host == self.me,
            settings: self.current_settings().cloned(),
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
            ai: vec![AiSeat {
                difficulty: "medium".into(),
                faction: None,
                team: None,
                start: None,
            }],
            rev: 0,
        }
    }

    #[test]
    fn messages_round_trip_and_bad_ones_are_dropped() {
        for m in [
            Msg::Hello {
                name: "Ann".into(),
                master: true,
            },
            Msg::State(settings()),
        ] {
            assert_eq!(decode(&blob(&m)), Some(m));
        }
        assert_eq!(
            String::from_utf8(blob(&Msg::Hello {
                name: "Ann".into(),
                master: true
            }))
            .unwrap(),
            r#"{"t":"hello","name":"Ann","master":true}"#
        );
        assert_eq!(
            decode(b"{\"t\":\"hello\",\"name\":\"[x]=y;\\u0007\",\"master\":false}"),
            Some(Msg::Hello {
                name: "[x]=y;".into(),
                master: false
            })
        );
        assert_eq!(
            decode(br#"{"t":"hello","name":"0123456789abcdefg","master":false}"#).unwrap(),
            Msg::Hello {
                name: "0123456789abcdef".into(),
                master: false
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
    fn the_master_hosts_and_only_the_host_sets_the_room() {
        let (mut a, mut b) = (Lobby::default(), Lobby::default());
        a.set_self(1, "Ann", Some(true));
        b.set_self(2, "Bob", Some(false));
        a.set_settings(settings()).unwrap();
        for m in a.outgoing() {
            b.receive(0, 1, &m);
        }
        for m in b.outgoing() {
            a.receive(0, 2, &m);
        }
        assert_eq!(
            (b.host(), b.view().settings.unwrap().map.as_str()),
            (1, "Tournament Desert")
        );
        assert!(
            b.set_settings(settings()).is_err(),
            "only the host sets the room"
        );
        // a forged state from a non-host is ignored
        let mut other = settings();
        other.map = "Forged".into();
        a.receive(0, 2, &blob(&Msg::State(other)));
        assert_eq!(a.view().settings.unwrap().map, "Tournament Desert");
        // sending the same settings again changes nothing
        let rev = a.view().settings.unwrap().rev;
        a.set_settings(settings()).unwrap();
        assert_eq!(a.view().settings.unwrap().rev, rev);
        a.set_settings(RoomSettings {
            cash: Some(20000),
            ..settings()
        })
        .unwrap();
        assert_ne!(a.view().settings.unwrap().rev, rev);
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
    fn a_new_host_never_reuses_the_old_hosts_revision() {
        let mut a = Lobby::default();
        a.set_self(1, "Ann", Some(true));
        a.set_settings(settings()).unwrap();
        let mut c = Lobby::default();
        c.set_self(3, "Cy", Some(true));
        c.set_settings(settings()).unwrap();
        assert_ne!(
            a.view().settings.unwrap().rev,
            c.view().settings.unwrap().rev
        );
    }
}
