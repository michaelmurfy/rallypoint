//! Relay state machine. No sockets or clocks in here: `handle` takes the sender and the time and returns
//! the datagrams to send, so it is testable without a network.
use generals_proto::secure::{self, Key, Session as Crypto};
use generals_proto::{ct_eq, is_game_packet, is_ra2_game_packet, map_chunk_len, map_chunks, map_end, sha256, Cookie, MapMsg, Packet, Reason, ServerStats, SyncEntry, SyncVerdict, Verifier, Vip, Wire, GAME_PORTS, LOBBY_PORT, MAP_PROTO, MAX_MAP_BYTES, MAX_SYNC_PLAYERS};
pub mod geo;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};

pub const SESSION_TIMEOUT_SECS: u64 = 30;
pub const MAX_ROOMS: usize = 256;
pub const ROOM_SIZE: usize = 8; // Generals' player limit
/// Wrong room passwords allowed per source address per window before it is cut off.
const PASSWORD_TRIES: u32 = 10;
const PASSWORD_WINDOW_SECS: u64 = 600;
pub const REGISTRATIONS_PER_HOUR: usize = 5;
/// Sign-ups the whole server will issue per hour, however many addresses ask (an attacker with many addresses,
/// e.g. a whole IPv6 range, must not be able to fill the serial file).
pub const REGISTRATIONS_PER_HOUR_TOTAL: usize = 300;
/// Sessions from one address (a household or LAN party sits behind one).
pub const SESSIONS_PER_IP: usize = 16;
/// Unknown serials one address may try per window before it is cut off (serials are 64 random bits).
const SERIAL_TRIES: u32 = 20;
/// Per session and second: more than this is a flood, and is dropped. A game uses a small fraction.
pub const SESSION_PACKETS_PER_SEC: u32 = 600;
pub const SESSION_BYTES_PER_SEC: u32 = 400_000;
/// Red Alert 2 lobby blobs per session and second: lobby chatter, never game traffic, so far below the game's rate.
pub const LOBBY_PER_SEC: u32 = 20;
/// A Register retry from the same address within this window gets the same serial back (UDP loss).
const REGISTER_DEDUP_SECS: u64 = 60;
const VIP_PREFIX: [u8; 3] = [10, 77, 0];

// Map sharing (see docs/send-map-threat-model.md). The relay only forwards what a transfer's two players have agreed to,
// stores nothing, and bounds every step.
/// Per session and second: offers, accepts, ends, cancels and presence (control), and chunks and acks (data). Data is also
/// held to `SESSION_BYTES_PER_SEC`, so a session carries about 400 kB of map a second at most.
pub const MAP_CTL_PER_SEC: u32 = 20;
pub const MAP_DATA_PER_SEC: u32 = 450;
/// A player's presence (`MapMsg::Hi`) is passed on at most this often (seconds).
const MAP_HI_EVERY_SECS: u64 = 2;
/// Open transfers one player may send, and one player may be offered, at a time; and one pair may have one.
const MAP_OPEN_OUT: usize = 4;
const MAP_OPEN_IN: usize = 4;
/// An offer waits this long for a person to answer; a transfer that has started dies after this much silence; nothing lives longer than the cap.
const MAP_OFFER_WAIT_SECS: u64 = 180;
const MAP_IDLE_SECS: u64 = 30;
const MAP_LIFETIME_SECS: u64 = 900;
/// Map bytes a player (serial) may offer in an hour, a room may accept in an hour, and the whole server relays per second
/// (a bucket with a burst of two seconds).
pub const MAP_BYTES_PER_HOUR_PLAYER: u64 = 64 << 20;
pub const MAP_BYTES_PER_HOUR_ROOM: u64 = 192 << 20;
pub const MAP_BYTES_PER_SEC_ALL: u64 = 4 << 20;
/// Chunks are only sent once, plus what loss makes the sender repeat: a transfer may relay this much more than its size.
const MAP_RESEND_ALLOWANCE: u64 = 64 << 10;

/// Serial file: one `SERIAL [label]` per line; a leading `!` marks it revoked. `#` lines are comments.
#[derive(Default, Clone)]
pub struct Serials {
    pub active: HashSet<String>,
    pub revoked: HashSet<String>,
}

impl Serials {
    pub fn parse(text: &str) -> Serials {
        let mut s = Serials::default();
        for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let first = l.split_whitespace().next().unwrap_or("");
            match first.strip_prefix('!') {
                Some(r) => s.revoked.insert(r.to_string()),
                None => s.active.insert(first.to_string()),
            };
        }
        s
    }
}

/// `XXXX-XXXX-XXXX-XXXX` from 8 random bytes (64 bits is plenty against online guessing at UDP rates).
pub fn format_serial(b: [u8; 8]) -> String {
    let h: String = b.iter().map(|x| format!("{x:02X}")).collect();
    format!("{}-{}-{}-{}", &h[0..4], &h[4..8], &h[8..12], &h[12..16])
}

pub type Rng = Box<dyn FnMut() -> Option<[u8; 8]> + Send>;

/// 64 random bits from the OS, on every OS: a fresh key is made with the system's generator (Windows has no /dev/urandom).
pub fn os_random() -> Option<[u8; 8]> {
    sha256(&[&secure::generate_keypair().0])[..8].try_into().ok()
}

struct Session {
    serial: String,
    room: String,
    vip: Vip,
    /// Keys for this client's encrypted traffic.
    crypto: Crypto,
    last_seen: u64,
    /// Packets and bytes seen from this session in second `window`.
    window: u64,
    pkts: u32,
    bytes: u32,
    /// Red Alert 2 lobby blobs in second `window` (see `LOBBY_PER_SEC`).
    lobby: u32,
    /// Order of joining (the room's master is its lowest).
    joined: u64,
    /// Map messages in second `window`: control and data (see `MAP_CTL_PER_SEC`), and the second of the last `Hi` passed on.
    map_ctl: u32,
    map_data: u32,
    map_hi: Option<u64>,
    /// When a Stronger AI change of theirs was last written to the log.
    ai_noted: Option<u64>,
}

/// One map transfer the relay is refereeing. It is keyed by (room, sender, receiver, id) and only lives while both players'
/// sessions (by serial) do.
struct Xfer {
    from_serial: String,
    to_serial: String,
    size: u32,
    hash: [u8; 32],
    accepted: bool,
    /// Bytes of map forwarded so far.
    relayed: u64,
    created: u64,
    last: u64,
}
type XferKey = (String, Vip, Vip, u32);

/// Datagrams to send, already encrypted.
type Out = Vec<(SocketAddr, Vec<u8>)>;

/// Frames of checksums kept per room while waiting for every player's report, and verdicts sent per room (a game that
/// has diverged stays diverged; one clear report is enough).
const SYNC_FRAMES_KEPT: usize = 16;
const SYNC_VERDICTS_PER_ROOM: u8 = 3;
/// A new game gets new verdicts, but not more often than this: frame numbers are the players' word.
const SYNC_RENEW_SECS: u64 = 30;
/// "Set Stronger AI" is written to the log at most this often per player.
const AI_NOTE_EVERY_SECS: u64 = 5;
/// Rooms one address (or IPv6 /64) may have players in when it opens another, so a few addresses cannot hold them all.
const ROOMS_PER_IP: usize = 4;

/// What the players of one room have reported about their simulation.
#[derive(Default)]
struct RoomSync {
    /// frame -> (player -> (checksum, claims to be the host))
    frames: BTreeMap<u32, HashMap<Vip, (u32, bool)>>,
    /// Highest frame each player has reported. Frames restart at 0 every game while this map (and the
    /// players' addresses) lives as long as the room, so a report below it means a new game started.
    highest: HashMap<Vip, u32>,
    verdicts: u8,
    /// When the verdicts were last given back for a new game.
    renewed: Option<u64>,
    /// Frames every player agreed on, and the last one.
    agreed: u32,
    last_agreed: u32,
}

/// Handshakes one socket, and one address (or IPv6 /64), may start per minute; each costs the server a key exchange.
/// The address gets more than a socket, so one noisy player cannot stop the others behind the same address from joining.
const HANDSHAKES_PER_MIN: u32 = 30;
const HANDSHAKES_PER_MIN_ADDRESS: u32 = 240;
/// A repeated first message is answered from memory instead of starting another session, for as long as its cookie is good:
/// otherwise a recorded one, sent again in the player's name, would end the session it opened.
const HANDSHAKE_CACHE_SECS: u64 = 120;
const HANDSHAKE_CACHE_MAX: usize = 65_536;

/// Rooms are created by the first player to join and live only while someone is in them.
pub struct Server {
    serials: Serials,
    sessions: HashMap<SocketAddr, Session>,
    rooms: HashMap<String, Verifier>,
    open: bool,
    rng: Rng,
    secret: [u8; 32],
    /// The server's long-term identity (private, public); clients pin the public half.
    identity: (Key, Key),
    hs_cache: HashMap<(SocketAddr, [u8; 32]), (u64, Vec<u8>)>,
    /// Handshakes by address (`None`) and by address and port.
    hs_rate: HashMap<(IpAddr, Option<u16>), (u64, u32)>,
    allow: Box<dyn Fn(IpAddr) -> bool + Send>,
    recent: HashMap<SocketAddr, (u64, String)>,
    by_ip: HashMap<IpAddr, Vec<u64>>,
    bad_passwords: HashMap<IpAddr, (u64, u32)>,
    new_serials: Vec<String>,
    sync: HashMap<String, RoomSync>,
    /// The "Stronger AI" level each room plays with, set by its master.
    room_ai: HashMap<String, u8>,
    /// Whether each room's level is locked to its master (missing means unlocked). While unlocked any player may set it.
    room_ai_locked: HashMap<String, bool>,
    join_seq: u64,
    /// serial -> virtual address last used in each room, kept while the room lives.
    room_vips: HashMap<String, HashMap<String, u8>>,
    all_signups: Vec<u64>,
    bad_serials: HashMap<IpAddr, (u64, u32)>,
    version: String,
    map_xfers: HashMap<XferKey, Xfer>,
    /// Map bytes offered per serial and accepted per room (hour start, bytes), and the server-wide relay bucket (second, bytes left).
    map_player_bytes: HashMap<String, (u64, u64)>,
    map_room_bytes: HashMap<String, (u64, u64)>,
    map_bucket: (u64, u64),
    /// Relay load: totals for the second in progress (`sec`), and the last full second.
    sec: u64,
    sec_pkts: u32,
    sec_bytes: u32,
    last_pps: u32,
    last_kbps: u32,
    /// Lines for the operator (joins, leaves, rejects, desyncs). The library does no I/O; `main` prints them.
    events: Vec<String>,
}

/// Address used for per-source limits. An IPv6 user typically owns a whole /64, so that is the unit; an IPv4-mapped
/// IPv6 address counts as the IPv4 one.
fn rate_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let mut o = a.octets();
                o[8..].fill(0);
                IpAddr::V6(o.into())
            }
        },
        v4 => v4,
    }
}

/// The bytes counted for `who` in the hour in progress; a new hour starts from nothing.
fn hour<'a>(budgets: &'a mut HashMap<String, (u64, u64)>, who: &str, now: u64) -> &'a mut (u64, u64) {
    let t = budgets.entry(who.to_string()).or_insert((now, 0));
    if now.saturating_sub(t.0) >= 3600 {
        *t = (now, 0);
    }
    t
}

fn fmt_vip(v: Vip) -> String {
    format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])
}

fn valid_room(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= generals_proto::MAX_ROOM
        && name == name.trim()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b" _.-:".contains(&b))
}

fn ip_bytes(ip: IpAddr) -> Vec<u8> {
    match ip {
        IpAddr::V4(a) => a.octets().to_vec(),
        IpAddr::V6(a) => a.octets().to_vec(),
    }
}

impl Server {
    /// Open registration: clients without a serial are issued one automatically.
    pub fn new(serials: Serials) -> Server {
        let mut s = Server {
            serials,
            sessions: HashMap::new(),
            rooms: HashMap::new(),
            open: true,
            rng: Box::new(os_random),
            secret: [0; 32],
            identity: secure::generate_keypair(),
            hs_cache: HashMap::new(),
            hs_rate: HashMap::new(),
            allow: Box::new(|_| true),
            recent: HashMap::new(),
            by_ip: HashMap::new(),
            bad_passwords: HashMap::new(),
            new_serials: vec![],
            sync: HashMap::new(),
            room_vips: HashMap::new(),
            room_ai: HashMap::new(),
            room_ai_locked: HashMap::new(),
            join_seq: 0,
            all_signups: vec![],
            bad_serials: HashMap::new(),
            version: String::new(),
            map_xfers: HashMap::new(),
            map_player_bytes: HashMap::new(),
            map_room_bytes: HashMap::new(),
            map_bucket: (0, 2 * MAP_BYTES_PER_SEC_ALL),
            sec: 0,
            sec_pkts: 0,
            sec_bytes: 0,
            last_pps: 0,
            last_kbps: 0,
            events: vec![],
        };
        s.reseed();
        s
    }

    /// New cookie secret from the current rng. If there is no entropy the secret stays zero and sign-ups are refused.
    fn reseed(&mut self) {
        let mut secret = [0u8; 32];
        for chunk in secret.chunks_mut(8) {
            match (self.rng)() {
                Some(b) => chunk.copy_from_slice(&b),
                None => {
                    self.secret = [0; 32];
                    return;
                }
            }
        }
        self.secret = secret;
    }

    /// Something worth a line in the log. Capped so a flood cannot grow it without bound between drains.
    fn note(&mut self, msg: String) {
        if self.events.len() < 500 {
            self.events.push(msg);
        }
    }

    pub fn take_events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.events)
    }

    /// `false` = only admin-issued serials (Register is refused).
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn set_rng(&mut self, rng: Rng) {
        self.rng = rng;
        self.reseed();
    }

    /// Who may start a session or sign up (e.g. a country filter). Existing sessions are not re-checked.
    pub fn set_allow(&mut self, allow: Box<dyn Fn(IpAddr) -> bool + Send>) {
        self.allow = allow;
    }

    /// Serials auto-issued since the last call; the caller must persist them.
    pub fn take_new_serials(&mut self) -> Vec<String> {
        std::mem::take(&mut self.new_serials)
    }

    /// Use a stored identity instead of the one made at start-up.
    pub fn set_identity(&mut self, private: Key, public: Key) {
        self.identity = (private, public);
    }

    pub fn public_key(&self) -> Key {
        self.identity.1
    }

    /// Shown to clients in their diagnostics.
    pub fn set_version(&mut self, v: &str) {
        self.version = v.chars().filter(|c| !c.is_control()).take(generals_proto::MAX_VERSION).collect();
    }

    pub fn room_count(&self) -> usize {
        self.rooms.len()
    }

    /// Replace the serial list (e.g. after the file changed). Sessions whose serial is no longer valid are dropped.
    pub fn set_serials(&mut self, serials: Serials) {
        self.sessions.retain(|_, s| serials.active.contains(&s.serial) && !serials.revoked.contains(&s.serial));
        self.serials = serials;
        self.gc_rooms();
    }

    pub fn expire(&mut self, now: u64) {
        let timed_out: Vec<SocketAddr> = self.sessions.iter().filter(|(_, s)| now.saturating_sub(s.last_seen) >= SESSION_TIMEOUT_SECS).map(|(a, _)| *a).collect();
        for a in timed_out {
            if let Some(s) = self.sessions.remove(&a) {
                self.note(format!("timeout: {} left room '{}' ({}, silent for {SESSION_TIMEOUT_SECS}s)", fmt_vip(s.vip), s.room, a));
            }
        }
        self.gc_rooms();
        self.gc_maps(now);
        self.recent.retain(|_, (t, _)| now.saturating_sub(*t) < REGISTER_DEDUP_SECS);
        self.by_ip.retain(|_, h| {
            h.retain(|t| now.saturating_sub(*t) < 3600);
            !h.is_empty()
        });
        self.bad_passwords.retain(|_, (t, _)| now.saturating_sub(*t) < PASSWORD_WINDOW_SECS);
        self.bad_serials.retain(|_, (t, _)| now.saturating_sub(*t) < PASSWORD_WINDOW_SECS);
        self.all_signups.retain(|t| now.saturating_sub(*t) < 3600);
        self.hs_cache.retain(|_, (t, _)| now.saturating_sub(*t) < HANDSHAKE_CACHE_SECS);
        self.hs_rate.retain(|_, (t, _)| now.saturating_sub(*t) < 60);
        self.roll(now);
    }

    /// Close the load window when the second changes; a gap of more than a second means it was idle.
    fn roll(&mut self, now: u64) {
        if now != self.sec {
            let idle = now > self.sec + 1;
            self.last_pps = if idle { 0 } else { self.sec_pkts };
            self.last_kbps = if idle { 0 } else { (self.sec_bytes as u64 * 8).div_ceil(1000).min(u32::MAX as u64) as u32 };
            self.sec = now;
            self.sec_pkts = 0;
            self.sec_bytes = 0;
        }
    }

    fn stats(&self, now: u64, room: &str) -> ServerStats {
        let players = self.sessions.len();
        let max_players = MAX_ROOMS * ROOM_SIZE;
        let pct = |n: usize, max: usize| (n * 100).div_ceil(max.max(1)).min(100) as u8; // anything in use shows at least 1%
        ServerStats {
            uptime_secs: now.min(u32::MAX as u64) as u32,
            rooms: self.rooms.len() as u16,
            players: players as u16,
            max_rooms: MAX_ROOMS as u16,
            max_players: max_players as u16,
            room_players: self.sessions.values().filter(|s| s.room == room).count() as u8,
            load_pct: pct(self.rooms.len(), MAX_ROOMS).max(pct(players, max_players)),
            pps: self.last_pps,
            kbps: self.last_kbps,
            version: self.version.clone(),
        }
    }

    /// A room exists only while it has members.
    /// The master of a room is the player who has been in it longest.
    fn is_master(&self, room: &str, addr: SocketAddr) -> bool {
        let mine = self.sessions.get(&addr).map(|s| s.joined);
        mine.is_some() && self.sessions.values().filter(|s| s.room == room).map(|s| s.joined).min() == mine
    }

    fn gc_rooms(&mut self) {
        let used: HashSet<&String> = self.sessions.values().map(|s| &s.room).collect();
        let gone: Vec<String> = self.rooms.keys().filter(|n| !used.contains(*n)).cloned().collect();
        let mut lines = vec![];
        for name in &gone {
            let (agreed, last, verdicts) = self.sync.get(name).map(|r| (r.agreed, r.last_agreed, r.verdicts)).unwrap_or_default();
            lines.push(format!("room '{name}' closed: {agreed} checked frames agreed (last {last}), {verdicts} desync verdicts"));
        }
        self.rooms.retain(|name, _| used.contains(name));
        self.sync.retain(|name, _| used.contains(name));
        self.room_vips.retain(|name, _| used.contains(name));
        self.room_ai.retain(|name, _| used.contains(name));
        self.room_ai_locked.retain(|name, _| used.contains(name));
        self.map_xfers.retain(|(room, ..), _| used.contains(room));
        self.map_room_bytes.retain(|name, _| used.contains(name));
        for l in lines {
            self.note(l);
        }
    }

    fn cookie(&self, from: SocketAddr, bucket: u64) -> Cookie {
        let h = sha256(&[&self.secret, &ip_bytes(from.ip()), &from.port().to_be_bytes(), &bucket.to_be_bytes()]);
        h[..16].try_into().unwrap()
    }

    /// One datagram in, the datagrams to send out. Anything that is not a valid handshake or authentic
    /// encrypted traffic gets no answer at all.
    pub fn handle(&mut self, from: SocketAddr, data: &[u8], now: u64) -> Out {
        self.roll(now);
        match Wire::decode(data) {
            Some(Wire::KeyRequest) if (self.allow)(from.ip()) => vec![(from, Wire::KeyReply { key: self.identity.1 }.encode())],
            Some(Wire::Hs1 { cookie, msg }) if (self.allow)(from.ip()) => self.handshake(from, cookie, msg, now),
            Some(Wire::Transport { data }) => self.transport(from, &data, now),
            _ => vec![], // everything else, server-to-client packets included, is never valid here
        }
    }

    /// First handshake message. Before any key exchange is spent on a sender, it must echo a cookie bound to its
    /// address (so spoofed floods cost one hash and a small reply), and stay under a per-address rate.
    fn handshake(&mut self, from: SocketAddr, cookie: Cookie, msg: Vec<u8>, now: u64) -> Out {
        if self.secret == [0; 32] {
            return vec![]; // no entropy: refuse rather than hand out guessable cookies or serials
        }
        let bucket = now / 60;
        let fresh = self.cookie(from, bucket);
        if !(cookie == fresh || (bucket > 0 && cookie == self.cookie(from, bucket - 1))) {
            return vec![(from, Wire::Challenge { cookie: fresh }.encode())];
        }
        // A retransmission (our reply was lost) gets the same reply, not a second session.
        let digest = sha256(&[&msg]);
        if let Some((_, reply)) = self.hs_cache.get(&(from, digest)) {
            return vec![(from, reply.clone())];
        }
        if self.hs_cache.len() >= HANDSHAKE_CACHE_MAX {
            return vec![];
        }
        // The socket first, so what one socket has too many of does not count against its address.
        for (port, cap) in [(Some(from.port()), HANDSHAKES_PER_MIN), (None, HANDSHAKES_PER_MIN_ADDRESS)] {
            let e = self.hs_rate.entry((rate_key(from.ip()), port)).or_insert((now, 0));
            if now.saturating_sub(e.0) >= 60 {
                *e = (now, 0);
            }
            if e.1 >= cap {
                return vec![];
            }
            e.1 += 1;
        }
        let Ok((first, pending)) = secure::server_accept(&self.identity.0, &msg, &cookie) else {
            return vec![]; // not encrypted to our key
        };
        let (answer, join) = match first {
            Packet::Register => {
                let a = self.register(from, now);
                match &a {
                    Packet::Issued { .. } => self.note(format!("sign-up: serial issued to {}", from.ip())),
                    Packet::Reject(r) => self.note(format!("sign-up from {} refused: {r:?}", from.ip())),
                    _ => {}
                }
                (a, None)
            }
            Packet::Hello { serial, room, verifier } => match self.hello(from, serial, room, verifier, now) {
                Ok(join) => (Packet::Welcome { vip: join.vip }, Some(join)),
                Err(r) => {
                    self.note(format!("join from {} refused: {r:?}", from.ip()));
                    (Packet::Reject(r), None)
                }
            },
            _ => return vec![],
        };
        let Ok((reply, crypto)) = pending.reply(&answer) else { return vec![] };
        if let Some(j) = join {
            let mut joined = self.join_seq;
            if let Some(old) = j.replaces {
                if let Some(o) = self.sessions.remove(&old) {
                    if o.room == j.room {
                        joined = o.joined; // a player who rejoins keeps their place, so being master survives a network change
                    }
                    self.note(format!("takeover: {} rejoined room '{}' from {} (was {})", fmt_vip(o.vip), o.room, from, old));
                }
            }
            self.sessions.remove(&from); // the socket had a session with another serial
            self.room_vips.entry(j.room.clone()).or_default().insert(j.serial.clone(), j.vip[3]);
            let new_room = self.rooms.insert(j.room.clone(), j.verifier).is_none();
            let n = self.sessions.values().filter(|s| s.room == j.room).count() + 1;
            let tail = j.serial.get(j.serial.len().saturating_sub(4)..).unwrap_or("?");
            self.note(format!("join: {} (serial ...{tail}, {}) {} room '{}', {n} in it", fmt_vip(j.vip), from, if new_room { "opened" } else { "entered" }, j.room));
            self.join_seq += 1;
            self.sessions.insert(from, Session { serial: j.serial, room: j.room, vip: j.vip, crypto, last_seen: now, window: now, pkts: 0, bytes: 0, lobby: 0, joined, map_ctl: 0, map_data: 0, map_hi: None, ai_noted: None });
            self.gc_rooms();
        }
        let reply = Wire::Hs2 { msg: reply }.encode();
        self.hs_cache.insert((from, digest), (now, reply.clone()));
        vec![(from, reply)]
    }

    /// Encrypted traffic from a client that has a session.
    fn transport(&mut self, from: SocketAddr, data: &[u8], now: u64) -> Out {
        let Some(me) = self.sessions.get_mut(&from) else {
            return vec![]; // unknown sender: no reply (the agent re-joins when its pings go unanswered)
        };
        let Some(pkt) = me.crypto.open(data) else {
            return vec![]; // forged, damaged, replayed: could be a spoofer, so do not answer
        };
        // Flood limit per session, counted after decryption so forged datagrams cannot use up a player's allowance; dropped
        // packets do not keep it alive.
        if me.window != now {
            (me.window, me.pkts, me.bytes, me.lobby, me.map_ctl, me.map_data) = (now, 0, 0, 0, 0, 0);
        }
        let size = data.len() as u32;
        if me.pkts >= SESSION_PACKETS_PER_SEC || me.bytes.saturating_add(size) > SESSION_BYTES_PER_SEC {
            return vec![];
        }
        me.pkts += 1;
        me.bytes += size;
        me.last_seen = now;
        let lobby_ok = matches!(pkt, Packet::Lobby { .. }) && me.lobby < LOBBY_PER_SEC;
        if lobby_ok {
            me.lobby += 1;
        }
        // Map messages have their own caps: data (chunks, acks) and control (everything else) by the second, and presence by its own timer.
        let map_ok = match &pkt {
            Packet::Map { msg: MapMsg::Data { .. } | MapMsg::Ack { .. }, .. } => me.map_data < MAP_DATA_PER_SEC && { me.map_data += 1; true },
            Packet::Map { msg: MapMsg::Hi { .. }, .. } => me.map_ctl < MAP_CTL_PER_SEC && me.map_hi.is_none_or(|t| now.saturating_sub(t) >= MAP_HI_EVERY_SECS) && { me.map_ctl += 1; me.map_hi = Some(now); true },
            Packet::Map { .. } => me.map_ctl < MAP_CTL_PER_SEC && { me.map_ctl += 1; true },
            _ => false,
        };
        let (my_vip, room) = (me.vip, me.room.clone());
        let ai_note = matches!(pkt, Packet::SetAi { .. } | Packet::SetAiLock { .. }) && me.ai_noted.is_none_or(|t| now.saturating_sub(t) >= AI_NOTE_EVERY_SECS);
        if ai_note {
            me.ai_noted = Some(now);
        }
        let same_room = |s: &Session| s.room == room;
        // The tunnel is for the game only: its two UDP ports, and datagrams the engine itself made.
        let game_ok = |src: u16, dst: u16, payload: &[u8], ports: &[u16]| GAME_PORTS.contains(&src) && ports.contains(&dst) && is_game_packet(payload);
        let replies: Vec<(SocketAddr, Packet)> = match pkt {
            Packet::Ping => {
                // The room's settings ride along with every ping answer, so a change reaches everyone within one ping.
                // The legacy `Room` goes to old clients; the fuller `RoomAi` says whether the level is locked.
                let master = self.is_master(&room, from);
                let ai = self.room_ai.get(&room).copied().unwrap_or(0);
                let locked = self.room_ai_locked.get(&room).copied().unwrap_or(false);
                vec![(from, Packet::Ping), (from, Packet::Room { master, ai }), (from, Packet::RoomAi { master, ai, locked })]
            }
            Packet::SetAi { level } => {
                // While the room is unlocked any player may set the level; once locked, only the master is heard.
                let locked = self.room_ai_locked.get(&room).copied().unwrap_or(false);
                if level <= generals_proto::MAX_AI_LEVEL && self.room_ai.get(&room).copied().unwrap_or(0) != level && (self.is_master(&room, from) || !locked) {
                    if ai_note {
                        self.note(format!("room '{room}': {} set Stronger AI to {level}", fmt_vip(my_vip)));
                    }
                    self.room_ai.insert(room.clone(), level);
                }
                vec![]
            }
            Packet::SetAiLock { locked } => {
                if self.is_master(&room, from) && self.room_ai_locked.get(&room).copied().unwrap_or(false) != locked {
                    if ai_note {
                        self.note(format!("room '{room}': master {} {} Stronger AI changes", fmt_vip(my_vip), if locked { "locked" } else { "unlocked" }));
                    }
                    self.room_ai_locked.insert(room.clone(), locked);
                }
                vec![]
            }
            Packet::StatsRequest => vec![(from, Packet::Stats(self.stats(now, &room)))],
            Packet::Crc { frame, crc, host } => self.record_crc(&room, my_vip, frame, crc, host, now),
            Packet::Leave => {
                self.note(format!("leave: {} left room '{}'", fmt_vip(my_vip), room));
                self.sessions.remove(&from);
                self.gc_rooms();
                vec![]
            }
            Packet::Bcast { src_port, dst_port, payload, .. } if game_ok(src_port, dst_port, &payload, &[LOBBY_PORT]) => self
                .sessions
                .iter()
                .filter(|(a, s)| **a != from && same_room(s))
                .map(|(a, _)| (*a, Packet::Bcast { vip: my_vip, src_port, dst_port, payload: payload.clone() }))
                .collect(),
            Packet::Data { vip, src_port, dst_port, payload } if game_ok(src_port, dst_port, &payload, &GAME_PORTS) => self
                .sessions
                .iter()
                .filter(|(a, s)| **a != from && same_room(s) && s.vip == vip)
                .map(|(a, _)| (*a, Packet::Data { vip: my_vip, src_port, dst_port, payload: payload.clone() }))
                .collect(),
            // Red Alert 2 (CnCNet tunnel v2 behind the agent): only the engine's own datagrams, only to one player of the same
            // room, who learns the sender's address.
            Packet::Tunnel { vip, payload } if is_ra2_game_packet(&payload) => self
                .sessions
                .iter()
                .filter(|(a, s)| **a != from && same_room(s) && s.vip == vip)
                .map(|(a, _)| (*a, Packet::Tunnel { vip: my_vip, payload: payload.clone() }))
                .collect(),
            Packet::Lobby { payload, .. } if lobby_ok => self
                .sessions
                .iter()
                .filter(|(a, s)| **a != from && same_room(s))
                .map(|(a, _)| (*a, Packet::Lobby { vip: my_vip, payload: payload.clone() }))
                .collect(),
            Packet::Map { vip, msg } if map_ok => self.map_msg(from, &room, my_vip, vip, msg, now),
            _ => vec![],
        };
        // Count what the relay actually forwarded (not pings and stats).
        for (_, p) in &replies {
            if let Packet::Map { msg: MapMsg::Data { bytes, .. }, .. } = p {
                self.sec_pkts = self.sec_pkts.saturating_add(1);
                self.sec_bytes = self.sec_bytes.saturating_add(bytes.len() as u32 + 14);
            }
            if let Packet::Bcast { payload, .. } | Packet::Data { payload, .. } | Packet::Tunnel { payload, .. } | Packet::Lobby { payload, .. } = p {
                self.sec_pkts = self.sec_pkts.saturating_add(1);
                self.sec_bytes = self.sec_bytes.saturating_add(payload.len() as u32 + 9);
            }
        }
        // Each recipient has its own keys.
        replies
            .into_iter()
            .filter_map(|(to, p)| self.sessions.get(&to).map(|s| (to, Wire::Transport { data: s.crypto.seal(&p) }.encode())))
            .collect()
    }

    /// Map sharing: what one player's message does to the transfers of its room. Returns who gets what. The sender is the
    /// session the packet came in on (`my_vip`); `to` is the only thing the payload decides, and only inside the sender's room.
    fn map_msg(&mut self, from: SocketAddr, room: &str, my_vip: Vip, to: Vip, msg: MapMsg, now: u64) -> Vec<(SocketAddr, Packet)> {
        let Some(my_serial) = self.sessions.get(&from).map(|s| s.serial.clone()) else { return vec![] };
        let others = |s: &Server| -> Vec<SocketAddr> { s.sessions.iter().filter(|(a, s)| **a != from && s.room == room).map(|(a, _)| *a).collect() };
        // The other player, if they are in this room.
        let peer: Option<(SocketAddr, String)> = self.sessions.iter().find(|(a, s)| **a != from && s.room == room && s.vip == to).map(|(a, s)| (*a, s.serial.clone()));
        // An answer from the relay to the sender, in the voice of the player it was meant for.
        let refuse = |id: u32, code: u8| vec![(from, Packet::Map { vip: to, msg: MapMsg::End { id, code } })];
        match msg {
            MapMsg::Hi { game, name, .. } => {
                let master = self.is_master(room, from);
                let mut out: Vec<(SocketAddr, Packet)> = others(self).into_iter().map(|a| (a, Packet::Map { vip: my_vip, msg: MapMsg::Hi { game, master, name: name.clone() } })).collect();
                out.push((from, Packet::Map { vip: [0; 4], msg: MapMsg::Caps { proto: MAP_PROTO, max_bytes: MAX_MAP_BYTES } }));
                out
            }
            MapMsg::Caps { .. } => vec![],
            MapMsg::Offer { id, game, size, players, hash, name, .. } => {
                let Some((peer_addr, peer_serial)) = peer else { return refuse(id, map_end::REFUSED) };
                let key = (room.to_string(), my_vip, to, id);
                let master = self.is_master(room, from);
                let offer = Packet::Map { vip: my_vip, msg: MapMsg::Offer { id, game, master, size, players, hash, name: name.clone() } };
                if let Some(x) = self.map_xfers.get_mut(&key) {
                    // The sender repeating an offer that is still waiting (a lost datagram, or keeping it alive): the same one again.
                    if !x.accepted && x.size == size && x.hash == hash && x.to_serial == peer_serial && x.from_serial == my_serial {
                        x.last = now;
                        return vec![(peer_addr, offer)];
                    }
                    return vec![];
                }
                let open = |f: &dyn Fn(&XferKey) -> bool, s: &Server| s.map_xfers.keys().filter(|k| &k.0 == room && f(k)).count();
                if open(&|k| k.1 == my_vip, self) >= MAP_OPEN_OUT || open(&|k| k.2 == to, self) >= MAP_OPEN_IN || open(&|k| k.1 == my_vip && k.2 == to, self) >= 1 {
                    return refuse(id, map_end::REFUSED);
                }
                // The sender's hourly budget is spent by offering, so a player cannot pester the others; the room's only by a map
                // somebody accepted (below), or one player's offers that go nowhere would use up everyone's.
                if hour(&mut self.map_player_bytes, &my_serial, now).1 + size as u64 > MAP_BYTES_PER_HOUR_PLAYER || hour(&mut self.map_room_bytes, room, now).1 + size as u64 > MAP_BYTES_PER_HOUR_ROOM {
                    self.note(format!("map offer refused in room '{room}': {} is over the hourly map budget", fmt_vip(my_vip)));
                    return refuse(id, map_end::REFUSED);
                }
                hour(&mut self.map_player_bytes, &my_serial, now).1 += size as u64;
                self.note(format!("map offer in room '{room}': {} -> {}, {} bytes", fmt_vip(my_vip), fmt_vip(to), size));
                self.map_xfers.insert(key, Xfer { from_serial: my_serial, to_serial: peer_serial, size, hash, accepted: false, relayed: 0, created: now, last: now });
                vec![(peer_addr, offer)]
            }
            // From here the message belongs to an open transfer. Receiver -> sender messages name the sender in `to`.
            MapMsg::Accept { id } | MapMsg::End { id, .. } | MapMsg::Ack { id, .. } => {
                let key = (room.to_string(), to, my_vip, id);
                let Some((peer_addr, peer_serial)) = peer else {
                    self.map_xfers.remove(&key);
                    return vec![];
                };
                let Some(x) = self.map_xfers.get_mut(&key) else { return vec![] };
                if x.to_serial != my_serial || x.from_serial != peer_serial {
                    self.map_xfers.remove(&key); // the address now belongs to someone else
                    return vec![];
                }
                x.last = now;
                match msg {
                    MapMsg::Accept { .. } if !x.accepted => {
                        x.accepted = true;
                        hour(&mut self.map_room_bytes, room, now).1 += x.size as u64;
                    }
                    MapMsg::Ack { next, .. } if x.accepted && next <= map_chunks(x.size) => {}
                    MapMsg::End { .. } => {
                        self.map_xfers.remove(&key);
                    }
                    _ => return vec![], // an accept twice, an ack before the accept or past the end
                }
                vec![(peer_addr, Packet::Map { vip: my_vip, msg })]
            }
            // Sender -> receiver messages.
            MapMsg::Data { id, seq, bytes } => {
                let key = (room.to_string(), my_vip, to, id);
                let Some((peer_addr, peer_serial)) = peer else {
                    self.map_xfers.remove(&key);
                    return vec![];
                };
                let Some(x) = self.map_xfers.get_mut(&key) else { return vec![] };
                if x.from_serial != my_serial || x.to_serial != peer_serial {
                    self.map_xfers.remove(&key);
                    return vec![];
                }
                // Only after the receiver said yes, only the chunks the offer's size has, each of its exact length, and no more
                // than the size plus a little for repeats.
                let n = bytes.len() as u64;
                if !x.accepted || seq >= map_chunks(x.size) || bytes.len() != map_chunk_len(x.size, seq) || x.relayed + n > x.size as u64 + MAP_RESEND_ALLOWANCE + x.size as u64 {
                    return vec![];
                }
                // The relay as a whole: a bucket refilled each second. Out of tokens, the chunk is dropped and the sender repeats it.
                let (sec, tokens) = &mut self.map_bucket;
                *tokens = (*tokens + now.saturating_sub(*sec) * MAP_BYTES_PER_SEC_ALL).min(2 * MAP_BYTES_PER_SEC_ALL);
                *sec = now;
                if *tokens < n {
                    return vec![];
                }
                *tokens -= n;
                x.relayed += n;
                x.last = now;
                vec![(peer_addr, Packet::Map { vip: my_vip, msg: MapMsg::Data { id, seq, bytes } })]
            }
            MapMsg::Cancel { id } => {
                let key = (room.to_string(), my_vip, to, id);
                match (self.map_xfers.get(&key).is_some_and(|x| x.from_serial == my_serial), peer) {
                    (true, Some((peer_addr, _))) => {
                        self.map_xfers.remove(&key);
                        vec![(peer_addr, Packet::Map { vip: my_vip, msg: MapMsg::Cancel { id } })]
                    }
                    (true, None) => {
                        self.map_xfers.remove(&key);
                        vec![]
                    }
                    _ => vec![],
                }
            }
        }
    }

    /// Drop transfers that went quiet, outlived their cap, or lost a player; and forget old hourly budgets.
    fn gc_maps(&mut self, now: u64) {
        let live: HashSet<(&str, Vip, &str)> = self.sessions.values().map(|s| (s.room.as_str(), s.vip, s.serial.as_str())).collect();
        self.map_xfers.retain(|(room, from, to, _), x| {
            let wait = if x.accepted { MAP_IDLE_SECS } else { MAP_OFFER_WAIT_SECS };
            now.saturating_sub(x.last) < wait
                && now.saturating_sub(x.created) < MAP_LIFETIME_SECS
                && live.contains(&(room.as_str(), *from, x.from_serial.as_str()))
                && live.contains(&(room.as_str(), *to, x.to_serial.as_str()))
        });
        self.map_player_bytes.retain(|_, (t, _)| now.saturating_sub(*t) < 3600);
        self.map_room_bytes.retain(|_, (t, _)| now.saturating_sub(*t) < 3600);
    }

    /// One player's checksum for a frame. When every player in the room has reported that frame the checksums are
    /// compared: all equal is the normal case and says nothing. Otherwise everyone in the room is told which frame
    /// diverged and, if a strict majority agreed, which players are the odd ones out.
    fn record_crc(&mut self, room: &str, vip: Vip, frame: u32, crc: u32, host: bool, now: u64) -> Vec<(SocketAddr, Packet)> {
        let members: Vec<(SocketAddr, Vip)> = self.sessions.iter().filter(|(_, s)| s.room == room).map(|(a, s)| (*a, s.vip)).collect();
        let sync = self.sync.entry(room.to_string()).or_default();
        // Reports of players who left are of no use, and must not take up the room's memory.
        let present = |v: &Vip| members.iter().any(|(_, m)| m == v);
        sync.highest.retain(|v, _| present(v));
        sync.frames.retain(|_, reports| {
            reports.retain(|v, _| present(v));
            !reports.is_empty()
        });
        // A new game looks like an old frame: frames restart at 0 while this map lives as long as the room, so a
        // report below this player's highest frame, or one repeating a frame with a different checksum (a repeated
        // report of the same game always carries the same one), starts a new game. Its older entries belong to the
        // previous game - a frame it never finished, after a lost packet, a crash or a quit between the reports -
        // and must not pair with the new game's fresh reports, so drop them here and renew the room's verdict
        // budget. Before the budget check, so a fresh game in a capped room is heard again. (A wildly reordered
        // packet could fake a new game; that only delays a verdict, it can never invent one.)
        let fresh_game = sync.highest.get(&vip).is_some_and(|&h| frame < h)
            || sync.frames.get(&frame).is_some_and(|r| r.get(&vip).is_some_and(|&(c, _)| c != crc));
        if fresh_game {
            sync.frames.retain(|_, reports| {
                reports.remove(&vip);
                !reports.is_empty()
            });
            sync.highest.insert(vip, frame);
            if sync.renewed.is_none_or(|t| now.saturating_sub(t) >= SYNC_RENEW_SECS) {
                sync.renewed = Some(now);
                sync.verdicts = 0;
            }
            sync.agreed = 0;
            sync.last_agreed = 0;
        } else {
            sync.highest.entry(vip).and_modify(|h| *h = (*h).max(frame)).or_insert(frame);
        }
        if sync.verdicts >= SYNC_VERDICTS_PER_ROOM {
            return vec![]; // enough reports for this room; the log has them
        }
        sync.frames.entry(frame).or_default().insert(vip, (crc, host));
        // Each player has their own newest frames kept, so nobody can push the others' reports out.
        let mine: Vec<u32> = sync.frames.iter().filter(|(_, r)| r.contains_key(&vip)).map(|(f, _)| *f).collect();
        for f in &mine[..mine.len().saturating_sub(SYNC_FRAMES_KEPT)] {
            if let Some(r) = sync.frames.get_mut(f) {
                r.remove(&vip);
            }
        }
        sync.frames.retain(|_, r| !r.is_empty());
        // The report itself may be the one just dropped: nothing to compare.
        let Some(reports) = sync.frames.get(&frame) else { return vec![] };
        if reports.len() < members.len().max(2) || !members.iter().all(|(_, v)| reports.contains_key(v)) {
            return vec![]; // still waiting for someone
        }
        let mut votes: HashMap<u32, usize> = HashMap::new();
        for (_, v) in &members {
            *votes.entry(reports[v].0).or_default() += 1;
        }
        if votes.len() == 1 {
            sync.frames.remove(&frame);
            sync.agreed += 1;
            sync.last_agreed = frame;
            return vec![]; // everyone agrees
        }
        // The host is the master: when exactly one player says it is the host, everyone else is measured against it.
        // (Two players claiming to be the host cancel out, and the majority decides instead.)
        let hosts: Vec<Vip> = members.iter().map(|(_, v)| *v).filter(|v| reports[v].1).collect();
        let (master, host, certain) = match hosts.as_slice() {
            [h] => (reports[h].0, Some(*h), true),
            _ => {
                let top = votes.iter().max_by_key(|(c, n)| (**n, std::cmp::Reverse(**c))).map(|(c, n)| (*c, *n)).unwrap();
                (top.0, None, top.1 * 2 > members.len())
            }
        };
        let mut players: Vec<SyncEntry> = members.iter().take(MAX_SYNC_PLAYERS).map(|(_, v)| SyncEntry { vip: *v, crc: reports[v].0, odd: certain && reports[v].0 != master }).collect();
        players.sort_by_key(|e| e.vip);
        sync.frames.remove(&frame);
        sync.verdicts += 1;
        let summary: Vec<String> = players.iter().map(|e| format!("{}={:08X}{}", fmt_vip(e.vip), e.crc, if e.odd { " (odd)" } else { "" })).collect();
        let (agreed, last) = (sync.agreed, sync.last_agreed);
        let verdict = Packet::Desync(SyncVerdict { frame, certain, host, players });
        let line = format!(
            "DESYNC room '{room}' frame {frame}: {}; host {}; {}; {agreed} frames agreed before it (last {last}){}",
            summary.join(", "),
            host.map(fmt_vip).unwrap_or_else(|| "unknown".into()),
            if certain { "certain" } else { "no clear majority" },
            if self.sync[room].verdicts >= SYNC_VERDICTS_PER_ROOM { "; further verdicts for this room are not reported" } else { "" }
        );
        self.note(line);
        members.into_iter().map(|(a, _)| (a, verdict.clone())).collect()
    }

    /// Sign-up (the cookie has already shown the sender can receive at its address).
    fn register(&mut self, from: SocketAddr, now: u64) -> Packet {
        if !self.open {
            return Packet::Reject(Reason::RegistrationClosed);
        }
        if let Some((t, serial)) = self.recent.get(&from) {
            if now.saturating_sub(*t) < REGISTER_DEDUP_SECS {
                return Packet::Issued { serial: serial.clone() };
            }
        }
        self.all_signups.retain(|t| now.saturating_sub(*t) < 3600);
        if self.all_signups.len() >= REGISTRATIONS_PER_HOUR_TOTAL {
            return Packet::Reject(Reason::RateLimited);
        }
        let hist = self.by_ip.entry(rate_key(from.ip())).or_default();
        hist.retain(|t| now.saturating_sub(*t) < 3600);
        if hist.len() >= REGISTRATIONS_PER_HOUR {
            return Packet::Reject(Reason::RateLimited);
        }
        let Some(bytes) = (self.rng)() else {
            return Packet::Reject(Reason::Full);
        };
        let serial = format_serial(bytes);
        hist.push(now);
        self.all_signups.push(now);
        self.serials.active.insert(serial.clone());
        self.recent.insert(from, (now, serial.clone()));
        self.new_serials.push(serial.clone());
        Packet::Issued { serial }
    }

    /// Decide a join. Nothing is stored until the reply has been built (see `handshake`).
    fn hello(&mut self, from: SocketAddr, serial: String, room: String, verifier: Verifier, now: u64) -> Result<Join, Reason> {
        if self.serials.revoked.contains(&serial) {
            return Err(Reason::Revoked);
        }
        if !self.serials.active.contains(&serial) {
            // Guessing serials: cut an address (or IPv6 /64) off after a few misses.
            let key = rate_key(from.ip());
            let e = self.bad_serials.entry(key).or_insert((now, 0));
            if now.saturating_sub(e.0) >= PASSWORD_WINDOW_SECS {
                *e = (now, 0);
            }
            if e.1 >= SERIAL_TRIES {
                return Err(Reason::RateLimited);
            }
            e.1 += 1;
            return Err(Reason::UnknownSerial);
        }
        if !valid_room(&room) {
            return Err(Reason::BadRoom);
        }
        // The same serial joining again (from a new address after a network change, or because the old session is stale
        // and the server has not noticed yet) takes over its old session instead of being refused: being locked out of
        // a room for the 30 s the server needs to forget a dead session was how a lobby went "stale" until a manual
        // disconnect and reconnect. Whoever holds the serial and the room password could join anyway.
        let replaces = self.sessions.iter().find(|(_, s)| s.serial == serial).map(|(a, _)| *a);
        let ip = rate_key(from.ip());
        if self.sessions.keys().filter(|a| **a != from && Some(**a) != replaces && rate_key(a.ip()) == ip).count() >= SESSIONS_PER_IP {
            return Err(Reason::RateLimited);
        }
        if self.bad_passwords.get(&ip).is_some_and(|&(t, n)| now.saturating_sub(t) < PASSWORD_WINDOW_SECS && n >= PASSWORD_TRIES) {
            return Err(Reason::RateLimited);
        }
        match self.rooms.get(&room) {
            Some(v) if !ct_eq(v, &verifier) => {
                let e = self.bad_passwords.entry(ip).or_insert((now, 0));
                if now.saturating_sub(e.0) >= PASSWORD_WINDOW_SECS {
                    *e = (now, 0);
                }
                e.1 += 1;
                return Err(Reason::WrongPassword);
            }
            Some(_) => {}
            None if self.rooms.len() >= MAX_ROOMS => return Err(Reason::Full),
            None if self.sessions.iter().filter(|(a, _)| **a != from && Some(**a) != replaces && rate_key(a.ip()) == ip).map(|(_, s)| &s.room).collect::<HashSet<_>>().len() >= ROOMS_PER_IP => return Err(Reason::RateLimited),
            None => {}
        }
        let used: HashSet<u8> = self.sessions.iter().filter(|(a, s)| **a != from && Some(**a) != replaces && s.room == room).map(|(_, s)| s.vip[3]).collect();
        if used.len() >= ROOM_SIZE {
            return Err(Reason::RoomFull);
        }
        // A returning player gets the virtual address they had: the game was started knowing it, and the other players'
        // lobbies refer to it, so a different one leaves them talking past each other.
        let remembered = self.room_vips.get(&room).and_then(|m| m.get(&serial)).copied().filter(|n| !used.contains(n));
        let Some(n) = remembered.or_else(|| (1..=254u8).find(|n| !used.contains(n))) else {
            return Err(Reason::RoomFull);
        };
        Ok(Join { serial, room, verifier, vip: [VIP_PREFIX[0], VIP_PREFIX[1], VIP_PREFIX[2], n], replaces })
    }
}

/// An accepted join, before its session exists.
struct Join {
    serial: String,
    room: String,
    verifier: Verifier,
    vip: Vip,
    /// The player's own older session, which this one takes over.
    replaces: Option<SocketAddr>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use generals_proto::{game_packet, room_verifier};

    fn addr(p: u16) -> SocketAddr {
        format!("127.0.0.1:{p}").parse().unwrap()
    }
    fn addr_from(ip: &str, p: u16) -> SocketAddr {
        format!("{ip}:{p}").parse().unwrap()
    }
    fn hello(s: &str, room: &str, pw: &str) -> Packet {
        Packet::Hello { serial: s.into(), room: room.into(), verifier: [pw.len() as u8; 32].map(|b| b ^ room.len() as u8) }
    }
    fn counting_rng() -> Rng {
        let mut n = 0u64;
        Box::new(move || {
            n += 1;
            Some(n.to_be_bytes())
        })
    }
    fn bcast(b: u8) -> Packet {
        Packet::Bcast { vip: [0; 4], src_port: 8086, dst_port: 8086, payload: game_packet(&[b]) }
    }
    fn data(vip: Vip, port: u16, payload: Vec<u8>) -> Packet {
        Packet::Data { vip, src_port: port, dst_port: port, payload }
    }

    /// A server plus the client side of every connection made to it, so tests can speak the real protocol:
    /// handshake with the cookie challenge, then encrypted traffic in both directions.
    struct World {
        s: Server,
        clients: HashMap<SocketAddr, Crypto>,
    }

    impl World {
        fn new(serials: &str) -> World {
            let mut s = Server::new(Serials::parse(serials));
            s.set_rng(counting_rng());
            World { s, clients: HashMap::new() }
        }
        fn standard() -> World {
            World::new("# c\nAAA first\nBBB\nDDD\n!CCC\n")
        }

        /// Ask for a cookie the way the agent does: a first message with the zero cookie, whose content does not matter.
        fn challenge(&mut self, from: SocketAddr, now: u64) -> ([u8; 16], Vec<u8>) {
            let probe = vec![0u8; 80];
            let out = self.s.handle(from, &Wire::Hs1 { cookie: [0; 16], msg: probe.clone() }.encode(), now);
            let Some(Wire::Challenge { cookie }) = out.first().and_then(|o| Wire::decode(&o.1)) else { panic!("expected a challenge, got {out:?}") };
            (cookie, probe)
        }

        /// A first handshake message from `from` with a valid cookie. `None`: the server stayed silent.
        fn handshake(&mut self, from: SocketAddr, first: &Packet, now: u64) -> Option<(Packet, Crypto)> {
            let (cookie, probe) = self.challenge(from, now);
            let (msg1, pending) = secure::client_start(&self.s.public_key(), first, &cookie).unwrap();
            let _ = probe;
            let out = self.s.handle(from, &Wire::Hs1 { cookie, msg: msg1 }.encode(), now);
            let Some(Wire::Hs2 { msg }) = out.first().and_then(|o| Wire::decode(&o.1)) else { return None };
            Some(pending.finish(&msg).unwrap())
        }

        /// Join as `from`; the reply is Welcome (and the keys are kept) or a Reject. Silence is a failure of the test.
        fn join(&mut self, from: SocketAddr, hello: Packet, now: u64) -> Packet {
            let (reply, crypto) = self.handshake(from, &hello, now).expect("the server answered");
            if matches!(reply, Packet::Welcome { .. }) {
                self.clients.insert(from, crypto);
            }
            reply
        }
        fn welcome(&mut self, from: SocketAddr, hello: Packet, now: u64) -> Vip {
            match self.join(from, hello, now) {
                Packet::Welcome { vip } => vip,
                p => panic!("expected Welcome, got {p:?}"),
            }
        }
        fn quick(&mut self, from: SocketAddr, serial: &str, room: &str, now: u64) -> Vip {
            self.welcome(from, hello(serial, room, ""), now)
        }

        /// Send `p` from `from` over its session; what each recipient decrypts.
        fn send(&mut self, from: SocketAddr, p: Packet, now: u64) -> Vec<(SocketAddr, Packet)> {
            let wire = Wire::Transport { data: self.clients[&from].seal(&p) }.encode();
            self.s
                .handle(from, &wire, now)
                .into_iter()
                .map(|(to, bytes)| {
                    let Some(Wire::Transport { data }) = Wire::decode(&bytes) else { panic!("not transport") };
                    (to, self.clients[&to].open(&data).expect("recipient can read it"))
                })
                .collect()
        }
        fn recipients(&mut self, from: SocketAddr, p: Packet, now: u64) -> Vec<SocketAddr> {
            self.send(from, p, now).into_iter().map(|o| o.0).collect()
        }
    }

    #[test]
    fn serial_checks() {
        let mut w = World::standard();
        assert_eq!(w.join(addr(1), hello("ZZZ", "r", ""), 0), Packet::Reject(Reason::UnknownSerial));
        assert_eq!(w.join(addr(1), hello("CCC", "r", ""), 0), Packet::Reject(Reason::Revoked));
        assert_eq!(w.quick(addr(1), "AAA", "r", 0), [10, 77, 0, 1]);
        // a second address cannot reuse the serial
        // ...it takes over the old session instead (see below)
        // the same address restarting (new handshake) takes its own session over
        assert_eq!(w.quick(addr(1), "AAA", "r", 2), [10, 77, 0, 1]);
    }

    #[test]
    fn serial_frees_after_timeout() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.s.expire(SESSION_TIMEOUT_SECS);
        assert!(matches!(w.join(addr(2), hello("AAA", "r", ""), SESSION_TIMEOUT_SECS), Packet::Welcome { .. }));
    }

    #[test]
    fn rooms_are_password_protected_and_isolated() {
        let mut w = World::standard();
        let j = |serial: &str, room: &str, pw: &str| Packet::Hello { serial: serial.into(), room: room.into(), verifier: room_verifier(room, pw) };
        w.welcome(addr(1), j("AAA", "lan", "pw"), 0);
        assert_eq!(w.join(addr(2), j("BBB", "lan", "nope"), 0), Packet::Reject(Reason::WrongPassword));
        assert_eq!(w.welcome(addr(2), j("BBB", "lan", "pw"), 0), [10, 77, 0, 2]);
        // a different room gets its own address space and sees nothing from "lan"
        assert_eq!(w.welcome(addr(3), j("DDD", "other", ""), 0), [10, 77, 0, 1]);
        assert_eq!(w.recipients(addr(1), bcast(1), 1), [addr(2)]);
        assert!(w.recipients(addr(3), bcast(2), 1).is_empty());
        // unicast cannot cross rooms: .2 exists only in "lan", so a player in "other" reaches nobody
        assert!(w.recipients(addr(3), data([10, 77, 0, 2], 8088, game_packet(&[1])), 1).is_empty());
        // ...while inside "lan" the same address is delivered
        assert_eq!(w.recipients(addr(2), data([10, 77, 0, 1], 8088, game_packet(&[1])), 1), [addr(1)]);
    }

    #[test]
    fn empty_rooms_remove_themselves() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r1", 0);
        w.quick(addr(2), "BBB", "r2", 0);
        assert_eq!(w.s.room_count(), 2);
        w.send(addr(1), Packet::Leave, 1); // explicit leave
        assert_eq!(w.s.room_count(), 1);
        w.s.expire(SESSION_TIMEOUT_SECS + 1); // timeout
        assert_eq!(w.s.room_count(), 0);
        // the name is free again, with a new password
        let h = Packet::Hello { serial: "AAA".into(), room: "r2".into(), verifier: room_verifier("r2", "new") };
        assert!(matches!(w.join(addr(5), h, SESSION_TIMEOUT_SECS + 2), Packet::Welcome { .. }));
    }

    #[test]
    fn room_limits_and_names() {
        let mut w = World::standard();
        for bad in ["", " x", "x ", "a/b", "<script>"] {
            assert_eq!(w.join(addr(1), hello("AAA", bad, ""), 0), Packet::Reject(Reason::BadRoom), "{bad:?}");
        }
        // too long to even be a valid message: no answer at all
        assert!(w.handshake(addr(1), &hello("AAA", &"x".repeat(33), ""), 0).is_none());
        let mut full = Serials::default();
        for i in 0..=ROOM_SIZE {
            full.active.insert(format!("S{i}"));
        }
        let mut w = World::standard();
        w.s.set_serials(full);
        for i in 0..ROOM_SIZE {
            w.quick(addr(100 + i as u16), &format!("S{i}"), "big", 0);
        }
        assert_eq!(w.join(addr(200), hello(&format!("S{ROOM_SIZE}"), "big", ""), 0), Packet::Reject(Reason::RoomFull));
    }

    #[test]
    fn password_guessing_is_rate_limited_per_address() {
        let mut w = World::standard();
        let j = |serial: &str, v: Verifier| Packet::Hello { serial: serial.into(), room: "r".into(), verifier: v };
        w.welcome(addr(1), j("AAA", room_verifier("r", "pw")), 0);
        for i in 0..PASSWORD_TRIES as u8 {
            assert_eq!(w.join(addr(9), j("BBB", [i; 32]), 1), Packet::Reject(Reason::WrongPassword));
        }
        assert_eq!(w.join(addr(9), j("BBB", [99; 32]), 2), Packet::Reject(Reason::RateLimited));
        // even the right password is refused from that address until the window passes
        assert_eq!(w.join(addr(9), j("BBB", room_verifier("r", "pw")), 3), Packet::Reject(Reason::RateLimited));
        w.s.expire(PASSWORD_WINDOW_SECS + 2);
        assert!(matches!(w.join(addr(9), j("BBB", room_verifier("r", "pw")), PASSWORD_WINDOW_SECS + 2), Packet::Welcome { .. }));
    }

    #[test]
    fn forged_replayed_and_unknown_traffic_gets_no_answer() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        let wire = Wire::Transport { data: w.clients[&addr(1)].seal(&bcast(1)) }.encode();
        assert_eq!(w.s.handle(addr(1), &wire, 1).len(), 1);
        assert!(w.s.handle(addr(1), &wire, 1).is_empty(), "replay");
        let mut bad = wire.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(w.s.handle(addr(1), &bad, 1).is_empty(), "damaged");
        assert!(w.s.handle(addr(7), &wire, 1).is_empty(), "unknown source, and no reply to say so");
        // someone else's keys, and a spoofer who knows the address but not the keys
        let other = World::standard().clients.len();
        assert_eq!(other, 0);
        let mut w2 = World::standard();
        w2.quick(addr(1), "AAA", "r", 0);
        let foreign = Wire::Transport { data: w2.clients[&addr(1)].seal(&bcast(1)) }.encode();
        assert!(w.s.handle(addr(1), &foreign, 2).is_empty());
        // plaintext packets (the old format, or an engine packet) are not a protocol here
        assert!(w.s.handle(addr(1), &bcast(1).encode(), 2).is_empty());
        assert!(w.s.handle(addr(1), &Wire::Hs2 { msg: vec![1; 50] }.encode(), 2).is_empty());
        // the genuine client carries on
        assert_eq!(w.recipients(addr(1), bcast(2), 3), [addr(2)]);
    }

    #[test]
    fn revoking_drops_live_session_and_room() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.s.set_serials(Serials::parse("!AAA\nBBB"));
        assert_eq!(w.s.room_count(), 0);
        let wire = Wire::Transport { data: w.clients[&addr(1)].seal(&Packet::Ping) }.encode();
        assert!(w.s.handle(addr(1), &wire, 1).is_empty());
    }

    #[test]
    fn register_needs_a_cookie_and_issues_a_working_serial() {
        let mut w = World::new("");
        let (cookie, _) = w.challenge(addr(1), 0);
        let (msg1, _) = secure::client_start(&w.s.public_key(), &Packet::Register, &cookie).unwrap();
        assert!(w.s.take_new_serials().is_empty(), "the challenge is stateless: nothing issued yet");
        // a cookie for another address does not work
        let out = w.s.handle(addr_from("127.0.0.2", 1), &Wire::Hs1 { cookie, msg: msg1.clone() }.encode(), 0);
        assert!(matches!(Wire::decode(&out[0].1), Some(Wire::Challenge { .. })));
        let (reply, _) = w.handshake(addr(1), &Packet::Register, 1).unwrap();
        let Packet::Issued { serial } = reply else { panic!("{reply:?}") };
        assert_eq!(w.s.take_new_serials(), [serial.clone()]);
        assert!(matches!(w.join(addr(1), hello(&serial, "r", ""), 2), Packet::Welcome { .. }));
        // a retry returns the same serial; an old cookie stops working after two minutes
        let (again, _) = w.handshake(addr(1), &Packet::Register, 5).unwrap();
        assert_eq!(again, Packet::Issued { serial });
        let out = w.s.handle(addr(3), &Wire::Hs1 { cookie, msg: msg1 }.encode(), 200);
        assert!(matches!(Wire::decode(&out[0].1), Some(Wire::Challenge { .. })));
    }

    #[test]
    fn register_is_rate_limited_per_ip_and_can_be_closed() {
        let mut w = World::new("");
        for p in 0..REGISTRATIONS_PER_HOUR as u16 {
            let (r, _) = w.handshake(addr_from(&format!("127.0.0.{}", 10 + p), 1), &Packet::Register, 0).unwrap();
            assert!(matches!(r, Packet::Issued { .. }), "{r:?}");
        }
        // a sixth from the same address
        let mut w = World::new("");
        let mut results = vec![];
        for p in 0..=REGISTRATIONS_PER_HOUR as u16 {
            results.push(w.handshake(addr(100 + p), &Packet::Register, 0).unwrap().0);
        }
        assert!(results[..REGISTRATIONS_PER_HOUR].iter().all(|r| matches!(r, Packet::Issued { .. })));
        assert_eq!(results[REGISTRATIONS_PER_HOUR], Packet::Reject(Reason::RateLimited));
        w.s.expire(3601);
        assert!(matches!(w.handshake(addr(999), &Packet::Register, 3601).unwrap().0, Packet::Issued { .. }));
        w.s.set_open(false);
        assert_eq!(w.handshake(addr(1), &Packet::Register, 3602).unwrap().0, Packet::Reject(Reason::RegistrationClosed));
    }

    #[test]
    fn unauthenticated_replies_are_never_bigger_than_the_request() {
        let mut w = World::standard();
        // key request: padded so the reply is smaller
        let req = Wire::KeyRequest.encode();
        let rsp = w.s.handle(addr(1), &req, 0).remove(0).1;
        assert!(rsp.len() < req.len());
        assert_eq!(Wire::decode(&rsp), Some(Wire::KeyReply { key: w.s.public_key() }));
        // a first handshake message without a cookie gets only a small challenge
        let (msg1, _) = secure::client_start(&w.s.public_key(), &hello("AAA", "r", ""), &[0; 16]).unwrap();
        let hs = Wire::Hs1 { cookie: [0; 16], msg: msg1 }.encode();
        assert!(w.s.handle(addr(1), &hs, 0).remove(0).1.len() <= hs.len());
        // garbage and short keys request get nothing
        assert!(w.s.handle(addr(1), &[20; 10], 0).is_empty());
    }

    #[test]
    fn handshakes_are_private_and_only_for_the_real_server_key() {
        let mut w = World::standard();
        let (cookie, _) = w.challenge(addr(1), 0);
        let (msg1, _) = secure::client_start(&w.s.public_key(), &hello("AAA", "secretroom", ""), &cookie).unwrap();
        assert!(!msg1.windows(3).any(|x| x == b"AAA") && !msg1.windows(10).any(|x| x == b"secretroom"));
        // a client that pinned some other key (an impostor server, or a changed identity) gets no answer
        let (_, wrong_pub) = secure::generate_keypair();
        let (bad1, _) = secure::client_start(&wrong_pub, &hello("AAA", "r", ""), &cookie).unwrap();
        assert!(w.s.handle(addr(1), &Wire::Hs1 { cookie, msg: bad1 }.encode(), 0).is_empty());
    }

    /// A recorded join (or sign-up) cannot be replayed from another address to take a player's serial or use up sign-ups.
    #[test]
    fn a_recorded_first_message_is_useless_from_another_address() {
        let mut w = World::standard();
        let victim = addr(1);
        let (cookie, _) = w.challenge(victim, 0);
        let (msg1, _) = secure::client_start(&w.s.public_key(), &hello("AAA", "r", ""), &cookie).unwrap();
        // what an eavesdropper on the victim's link records: the cookie and the message
        let attacker = addr_from("203.0.113.9", 4000);
        let (their_cookie, _) = w.challenge(attacker, 0);
        assert!(w.s.handle(attacker, &Wire::Hs1 { cookie: their_cookie, msg: msg1.clone() }.encode(), 1).is_empty(), "wrong cookie for the message: dropped");
        assert!(w.s.handle(attacker, &Wire::Hs1 { cookie, msg: msg1 }.encode(), 1).len() == 1, "the victim's cookie is only valid for the victim's address, so this is a Challenge");
        assert!(matches!(Wire::decode(&w.s.handle(attacker, &Wire::Hs1 { cookie, msg: vec![9; 80] }.encode(), 1)[0].1), Some(Wire::Challenge { .. })));
        assert_eq!(w.s.sessions.len(), 0, "no session was created for the attacker");
        assert!(matches!(w.join(victim, hello("AAA", "r", ""), 2), Packet::Welcome { .. }), "the real player is not locked out");
    }

    #[test]
    fn a_retransmitted_first_message_gets_the_same_answer_not_a_second_session() {
        let mut w = World::standard();
        let (cookie, _) = w.challenge(addr(1), 0);
        let (msg1, pending) = secure::client_start(&w.s.public_key(), &hello("AAA", "r", ""), &cookie).unwrap();
        let hs = |cookie| Wire::Hs1 { cookie, msg: msg1.clone() }.encode();
        let first = w.s.handle(addr(1), &hs(cookie), 0);
        let again = w.s.handle(addr(1), &hs(cookie), 1);
        assert_eq!(first, again);
        let Some(Wire::Hs2 { msg }) = Wire::decode(&first[0].1) else { panic!() };
        assert!(matches!(pending.finish(&msg).unwrap().0, Packet::Welcome { vip: [10, 77, 0, 1] }));
        assert_eq!(w.s.sessions.len(), 1);
    }

    #[test]
    fn handshakes_cost_a_rate_limit_per_address() {
        let mut w = World::new("");
        let mut answered = 0;
        for p in 0..HANDSHAKES_PER_MIN_ADDRESS + 10 {
            let from = addr(1000 + p as u16);
            let (cookie, _) = w.challenge(from, 0);
            let (msg1, _) = secure::client_start(&w.s.public_key(), &Packet::Register, &cookie).unwrap();
            if !w.s.handle(from, &Wire::Hs1 { cookie, msg: msg1 }.encode(), 0).is_empty() {
                answered += 1;
            }
        }
        assert_eq!(answered, HANDSHAKES_PER_MIN_ADDRESS, "the rest is dropped without any answer");
    }

    #[test]
    fn country_filter_silences_blocked_sources() {
        let mut w = World::standard();
        w.s.set_allow(Box::new(|ip| ip.to_string().starts_with("127.")));
        let (msg1, _) = secure::client_start(&w.s.public_key(), &hello("AAA", "r", ""), &[0; 16]).unwrap();
        let blocked = addr_from("8.8.8.8", 1);
        assert!(w.s.handle(blocked, &Wire::Hs1 { cookie: [0; 16], msg: msg1 }.encode(), 0).is_empty());
        assert!(w.s.handle(blocked, &Wire::KeyRequest.encode(), 0).is_empty());
        assert!(matches!(w.join(addr(1), hello("AAA", "r", ""), 0), Packet::Welcome { .. }));
    }

    #[test]
    fn serial_format() {
        assert_eq!(format_serial([0xAB, 0xCD, 0, 1, 2, 3, 4, 5]), "ABCD-0001-0203-0405");
    }

    #[test]
    fn only_game_traffic_is_relayed() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        let vb = w.quick(addr(2), "BBB", "r", 0);
        let ok = |w: &mut World, p: Packet| w.send(addr(1), p, 1).len();
        // the engine's own datagrams on its two ports pass
        assert_eq!(ok(&mut w, data(vb, 8088, game_packet(b"hello"))), 1);
        assert_eq!(ok(&mut w, data(vb, 8086, game_packet(b"hello"))), 1);
        // anything else does not: not a game packet, a foreign port, a broadcast outside the lobby, too big
        assert_eq!(ok(&mut w, data(vb, 8088, b"GET / HTTP/1.1\r\n\r\n".to_vec())), 0, "not a game packet");
        assert_eq!(ok(&mut w, data(vb, 8088, vec![0; 64])), 0);
        assert_eq!(ok(&mut w, data(vb, 53, game_packet(b"hello"))), 0, "foreign port");
        assert_eq!(ok(&mut w, data(vb, 8088, game_packet(&[7; 2000]))), 0, "oversized");
        assert_eq!(ok(&mut w, Packet::Data { vip: vb, src_port: 8088, dst_port: 443, payload: game_packet(b"x") }), 0);
        assert_eq!(ok(&mut w, Packet::Bcast { vip: [0; 4], src_port: 8088, dst_port: 8088, payload: game_packet(b"x") }), 0, "broadcast is for the lobby port only");
        assert_eq!(ok(&mut w, bcast(1)), 1);
        // a corrupted game packet fails its CRC
        let mut bad = game_packet(b"hello");
        bad[8] ^= 0x40;
        assert_eq!(ok(&mut w, data(vb, 8088, bad)), 0);
    }

    #[test]
    fn ra2_rooms_are_namespaced_by_a_prefix() {
        let mut w = World::standard();
        let a = w.quick(addr(1), "AAA", "ra2:lan", 0);
        let b = w.quick(addr(2), "BBB", "lan", 0);
        assert_eq!(a, b, "a separate room, so the same first address");
        assert_eq!(w.recipients(addr(1), Packet::Lobby { vip: [0; 4], payload: vec![1] }, 1), Vec::<SocketAddr>::new());
    }

    #[test]
    fn tunnel_goes_to_one_player_of_the_room_with_the_sender_address() {
        let mut w = World::standard();
        let va = w.quick(addr(1), "AAA", "ra2:r", 0);
        let vb = w.quick(addr(2), "BBB", "ra2:r", 0);
        let vd = w.quick(addr(3), "DDD", "ra2:other", 0);
        let t = |vip: Vip, payload: Vec<u8>| Packet::Tunnel { vip, payload };
        let g = generals_proto::ra2_game_packet(b"frame");
        assert_eq!(w.send(addr(1), t(vb, g.clone()), 1), vec![(addr(2), t(va, g.clone()))], "the receiver learns who sent it");
        let full = generals_proto::ra2_game_packet(&[7; generals_proto::MAX_RA2_DATAGRAM - 20]);
        assert_eq!(w.send(addr(2), t(va, full), 1).len(), 1, "a full-size datagram passes");
        // the same address in another room, an address nobody has, and oneself: nothing goes anywhere
        assert_eq!(vd, va);
        assert!(w.send(addr(3), t(vb, g.clone()), 1).is_empty(), "rooms never cross");
        assert!(w.send(addr(1), t([10, 77, 0, 99], g.clone()), 1).is_empty(), "unknown address");
        assert!(w.send(addr(1), t(va, g.clone()), 1).is_empty(), "not back to the sender");
        // not something the game made: a bad checksum, anything else, or a Generals packet
        let mut bad = g.clone();
        bad[20] ^= 1;
        for p in [bad, vec![7; 3], b"GET / HTTP/1.1\r\n\r\n".to_vec(), generals_proto::game_packet(b"Generals"), vec![0; generals_proto::MAX_TUNNEL_PAYLOAD]] {
            assert!(w.send(addr(1), t(vb, p.clone()), 1).is_empty(), "{p:?}");
        }
        // too big or empty does not decode, so it is dropped without an answer (what an old server does with the new tags too)
        assert!(w.send(addr(1), t(vb, vec![0; generals_proto::MAX_TUNNEL_PAYLOAD + 1]), 2).is_empty());
        assert!(w.send(addr(1), t(vb, vec![]), 2).is_empty());
        assert!(w.send(addr(1), Packet::Lobby { vip: vb, payload: vec![0; generals_proto::MAX_LOBBY_PAYLOAD + 1] }, 2).is_empty());
    }

    #[test]
    fn lobby_reaches_everyone_else_in_the_room_and_is_rate_capped() {
        let mut w = World::standard();
        let va = w.quick(addr(1), "AAA", "ra2:r", 0);
        w.quick(addr(2), "BBB", "ra2:r", 0);
        w.quick(addr(3), "DDD", "ra2:r", 0);
        let lobby = |b: u8| Packet::Lobby { vip: [1, 2, 3, 4], payload: vec![b] };
        let mut got = w.send(addr(1), lobby(5), 1);
        got.sort_by_key(|o| o.0);
        assert_eq!(got, vec![(addr(2), Packet::Lobby { vip: va, payload: vec![5] }), (addr(3), Packet::Lobby { vip: va, payload: vec![5] })], "not to the sender, vip is the sender's");
        let passed = (0..LOBBY_PER_SEC + 10).filter(|_| !w.send(addr(1), lobby(1), 5).is_empty()).count();
        assert_eq!(passed as u32, LOBBY_PER_SEC);
        assert_eq!(w.send(addr(1), lobby(1), 6).len(), 2, "the cap is per second");
        assert_eq!(w.send(addr(1), Packet::Ping, 5).len(), 3, "pings are not counted against it (Ping + Room + RoomAi)");
    }

    #[test]
    fn a_flooding_session_is_cut_off_but_others_are_not() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        let sent = (0..SESSION_PACKETS_PER_SEC + 50).filter(|_| !w.send(addr(1), bcast(1), 5).is_empty()).count();
        assert_eq!(sent as u32, SESSION_PACKETS_PER_SEC);
        assert_eq!(w.send(addr(2), bcast(1), 5).len(), 1, "another player is unaffected");
        assert_eq!(w.send(addr(1), bcast(1), 6).len(), 1, "the limit is per second");
        // bytes are limited too
        let big = game_packet(&[9; 1000]);
        let n = (0..1000).filter(|_| !w.send(addr(2), Packet::Bcast { vip: [0; 4], src_port: 8086, dst_port: 8086, payload: big.clone() }, 9).is_empty()).count();
        assert!(n as u32 * 1030 <= SESSION_BYTES_PER_SEC + 1030 && n > 100, "{n}");
    }

    #[test]
    fn stats_describe_the_relay_without_leaking_other_rooms() {
        let mut w = World::standard();
        w.s.set_version("0.1.0-test");
        w.quick(addr(1), "AAA", "alpha", 0);
        w.quick(addr(2), "BBB", "alpha", 0);
        w.quick(addr(3), "DDD", "beta", 0);
        for _ in 0..4 {
            w.send(addr(1), bcast(1), 10);
        }
        w.s.expire(11); // closes second 10
        let out = w.send(addr(1), Packet::StatsRequest, 11);
        let Packet::Stats(st) = &out[0].1 else { panic!("{out:?}") };
        assert_eq!((st.rooms, st.players, st.room_players, st.max_rooms), (2, 3, 2, MAX_ROOMS as u16));
        assert_eq!((st.pps, st.uptime_secs, st.version.as_str()), (4, 11, "0.1.0-test"));
        assert_eq!(st.load_pct, 1, "3 of 2048 players, 2 of 256 rooms");
        assert!(st.kbps > 0);
        // an idle second reads as zero
        w.s.expire(20);
        let Packet::Stats(st) = &w.send(addr(1), Packet::StatsRequest, 20)[0].1 else { panic!() };
        assert_eq!(st.pps, 0);
    }

    #[test]
    fn one_address_cannot_hold_unlimited_sessions() {
        let mut serials = String::new();
        for i in 0..SESSIONS_PER_IP + 2 {
            serials += &format!("S{i}\n");
        }
        let mut w = World::new(&serials);
        for i in 0..SESSIONS_PER_IP {
            w.quick(addr_from("203.0.113.5", 1000 + i as u16), &format!("S{i}"), &format!("room{}", i / ROOM_SIZE), 0);
        }
        let over = hello(&format!("S{SESSIONS_PER_IP}"), "room2", "");
        assert_eq!(w.join(addr_from("203.0.113.5", 2000), over.clone(), 0), Packet::Reject(Reason::RateLimited));
        assert!(matches!(w.join(addr_from("203.0.113.6", 2000), over, 0), Packet::Welcome { .. }), "a different address is fine");
    }

    #[test]
    fn ipv6_limits_apply_to_the_whole_64() {
        assert_eq!(rate_key("2001:db8:1:2:aaaa:bbbb:cccc:dddd".parse().unwrap()), rate_key("2001:db8:1:2::1".parse().unwrap()));
        assert_ne!(rate_key("2001:db8:1:2::1".parse().unwrap()), rate_key("2001:db8:1:3::1".parse().unwrap()));
        assert_eq!(rate_key("::ffff:192.0.2.1".parse().unwrap()), "192.0.2.1".parse::<IpAddr>().unwrap());
        let mut w = World::standard();
        for i in 0..SERIAL_TRIES {
            let from: SocketAddr = format!("[2001:db8::{:x}]:5000", i + 1).parse().unwrap(); // a new address each time, same /64
            assert_eq!(w.join(from, hello(&format!("NOPE{i}"), "r", ""), 0), Packet::Reject(Reason::UnknownSerial));
            w.s.hs_rate.clear(); // the handshake limit is its own test; this one is about serial guessing
        }
        let from: SocketAddr = "[2001:db8::ffff]:5000".parse().unwrap();
        assert_eq!(w.join(from, hello("NOPE", "r", ""), 0), Packet::Reject(Reason::RateLimited), "serial guessing is cut off");
    }

    #[test]
    fn sign_ups_have_a_global_hourly_cap() {
        let mut w = World::new("");
        let mut issued = 0;
        'outer: for a in 0..=255u8 {
            for b in 0..=255u8 {
                match w.handshake(addr_from(&format!("198.51.{a}.{b}"), 4000), &Packet::Register, 0).unwrap().0 {
                    Packet::Issued { .. } => issued += 1,
                    Packet::Reject(Reason::RateLimited) => break 'outer,
                    p => panic!("{p:?}"),
                }
            }
        }
        assert_eq!(issued, REGISTRATIONS_PER_HOUR_TOTAL);
        // the hour passes
        assert!(matches!(w.handshake(addr_from("198.51.100.1", 4000), &Packet::Register, 3700).unwrap().0, Packet::Issued { .. }));
    }

    #[test]
    fn the_first_player_in_a_room_is_its_master_and_sets_the_ai_level() {
        let mut w = World::standard();
        let (a, b) = (addr(1), addr(2));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        let room = |w: &mut World, who| w.send(who, Packet::Ping, 1).into_iter().find_map(|(_, p)| if let Packet::Room { master, ai } = p { Some((master, ai)) } else { None }).unwrap();
        assert_eq!(room(&mut w, a), (true, 0));
        assert_eq!(room(&mut w, b), (false, 0));
        // unlocked, so anyone may set it; last write wins
        w.send(b, Packet::SetAi { level: 3 }, 1);
        assert_eq!(room(&mut w, a), (true, 3));
        w.send(a, Packet::SetAi { level: 2 }, 1);
        assert_eq!(room(&mut w, a), (true, 2));
        assert_eq!(room(&mut w, b), (false, 2), "everyone is told");
        // the master leaves: the next player is master and the level stays
        w.send(a, Packet::Leave, 2);
        assert_eq!(room(&mut w, b), (true, 2));
    }

    #[test]
    fn locking_the_ai_level_leaves_further_changes_to_the_master() {
        let mut w = World::standard();
        let (a, b) = (addr(1), addr(2));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        let room = |w: &mut World, who| w.send(who, Packet::Ping, 1).into_iter().find_map(|(_, p)| if let Packet::RoomAi { master, ai, locked } = p { Some((master, ai, locked)) } else { None }).unwrap();
        let legacy = |w: &mut World, who| w.send(who, Packet::Ping, 1).into_iter().find_map(|(_, p)| if let Packet::Room { master, ai } = p { Some((master, ai)) } else { None }).unwrap();
        assert_eq!(room(&mut w, a), (true, 0, false), "new rooms are unlocked");
        assert_eq!(legacy(&mut w, a), (true, 0), "old clients still get the legacy Room");
        // only the master may lock it
        w.send(b, Packet::SetAiLock { locked: true }, 1);
        assert_eq!(room(&mut w, a), (true, 0, false));
        w.send(a, Packet::SetAiLock { locked: true }, 1);
        assert_eq!(room(&mut w, a), (true, 0, true));
        assert_eq!(room(&mut w, b), (false, 0, true), "everyone is told");
        // locked: anyone but the master is ignored
        w.send(b, Packet::SetAi { level: 3 }, 1);
        assert_eq!(room(&mut w, b), (false, 0, true));
        assert_eq!(legacy(&mut w, b), (false, 0), "the legacy Room agrees");
        w.send(a, Packet::SetAi { level: 2 }, 1);
        assert_eq!(room(&mut w, b), (false, 2, true));
        // only the master may unlock it again
        w.send(b, Packet::SetAiLock { locked: false }, 1);
        assert_eq!(room(&mut w, b), (false, 2, true));
        w.send(a, Packet::SetAiLock { locked: false }, 1);
        assert_eq!(room(&mut w, b), (false, 2, false));
        w.send(b, Packet::SetAi { level: 1 }, 1);
        assert_eq!(room(&mut w, a), (true, 1, false));
    }

    #[test]
    fn checksums_are_compared_and_a_disagreement_is_reported_to_the_room() {
        let mut w = World::standard();
        let (a, b, c) = (addr(1), addr(2), addr(3));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        // agreeing checksums say nothing at all
        assert!(w.send(a, Packet::Crc { frame: 100, crc: 7, host: false }, 1).is_empty());
        assert!(w.send(b, Packet::Crc { frame: 100, crc: 7, host: false }, 1).is_empty());
        // two players who differ: told to both, but nobody can say who is right
        assert!(w.send(a, Packet::Crc { frame: 200, crc: 1, host: false }, 2).is_empty(), "waits for the other player");
        let out = w.send(b, Packet::Crc { frame: 200, crc: 2, host: false }, 2);
        assert_eq!(out.iter().map(|o| o.0).collect::<Vec<_>>().len(), 2);
        let Packet::Desync(v) = &out[0].1 else { panic!("{out:?}") };
        assert_eq!((v.frame, v.certain, v.host), (200, false, None));
        assert_eq!(v.players.iter().map(|e| (e.vip, e.crc, e.odd)).collect::<Vec<_>>(), [([10, 77, 0, 1], 1, false), ([10, 77, 0, 2], 2, false)]);
        // three players: the one against two others is named
        let mut w = World::standard();
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        w.quick(c, "DDD", "r", 0);
        w.send(a, Packet::Crc { frame: 300, crc: 5, host: false }, 1);
        w.send(c, Packet::Crc { frame: 300, crc: 5, host: false }, 1);
        let out = w.send(b, Packet::Crc { frame: 300, crc: 9, host: false }, 1);
        assert_eq!(out.len(), 3, "everyone in the room is told");
        let Packet::Desync(v) = &out[0].1 else { panic!() };
        assert!(v.certain);
        assert_eq!(v.players.iter().filter(|e| e.odd).map(|e| e.vip).collect::<Vec<_>>(), [[10, 77, 0, 2]]);
    }

    #[test]
    fn the_operator_log_names_joins_desyncs_and_closed_rooms() {
        let (a, b) = (addr(1), addr(2));
        let mut w = World::standard();
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        w.send(a, Packet::Crc { frame: 100, crc: 7, host: true }, 1);
        w.send(b, Packet::Crc { frame: 100, crc: 7, host: false }, 1);
        w.send(a, Packet::Crc { frame: 200, crc: 1, host: true }, 2);
        w.send(b, Packet::Crc { frame: 200, crc: 2, host: false }, 2);
        w.send(a, Packet::Leave, 3);
        w.send(b, Packet::Leave, 3);
        let log = w.s.take_events().join("\n");
        assert!(log.contains("join: 10.77.0.1") && log.contains("opened room 'r', 1 in it") && log.contains("entered room 'r', 2 in it"), "{log}");
        assert!(log.contains("DESYNC room 'r' frame 200") && log.contains("10.77.0.2=00000002 (odd)") && log.contains("host 10.77.0.1; certain; 1 frames agreed"), "{log}");
        assert!(log.contains("leave: 10.77.0.1") && log.contains("room 'r' closed: 1 checked frames agreed (last 100), 1 desync verdicts"), "{log}");
        assert!(w.s.take_events().is_empty(), "drained");
    }

    /// A network change gives the player a new source address while the server still holds the old session. The rejoin
    /// takes the old session over and keeps the virtual address, so the game started with it and the others' lobbies stay valid.
    #[test]
    fn a_rejoining_player_takes_over_and_keeps_their_virtual_address() {
        let mut w = World::standard();
        assert_eq!(w.quick(addr(1), "AAA", "r", 0), [10, 77, 0, 1]);
        assert_eq!(w.quick(addr(2), "BBB", "r", 0), [10, 77, 0, 2]);
        // BBB reappears from a new address while the old one is still registered
        assert_eq!(w.quick(addr(22), "BBB", "r", 5), [10, 77, 0, 2]);
        assert_eq!(w.s.sessions.len(), 2, "the old session is gone");
        let to_b = w.recipients(addr(1), Packet::Data { vip: [10, 77, 0, 2], src_port: 8088, dst_port: 8088, payload: game_packet(b"x") }, 6);
        assert_eq!(to_b, [addr(22)], "traffic follows the new address");
        // BBB and DDD drop out while AAA stays; DDD comes back first and still gets .3, not the lower free .2
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        w.quick(addr(3), "DDD", "r", 0);
        w.send(addr(1), Packet::Ping, SESSION_TIMEOUT_SECS);
        w.s.expire(SESSION_TIMEOUT_SECS + 5);
        assert_eq!(w.s.sessions.len(), 1, "only AAA is left");
        assert_eq!(w.quick(addr(3), "DDD", "r", SESSION_TIMEOUT_SECS + 6), [10, 77, 0, 3]);
        assert_eq!(w.quick(addr(2), "BBB", "r", SESSION_TIMEOUT_SECS + 7), [10, 77, 0, 2]);
    }

    #[test]
    fn a_report_for_an_old_frame_cannot_crash_the_server() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        for f in 100..100 + SYNC_FRAMES_KEPT as u32 {
            w.send(addr(1), Packet::Crc { frame: f, crc: 1, host: false }, 1);
        }
        // older than every frame kept: it is stored, trimmed away again, and must not be looked up afterwards
        assert!(w.send(addr(1), Packet::Crc { frame: 5, crc: 1, host: false }, 1).is_empty());
        assert!(w.s.sync["r"].frames.len() <= SYNC_FRAMES_KEPT);
    }

    #[test]
    fn sync_reports_are_bounded_and_per_room() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r1", 0);
        w.quick(addr(2), "BBB", "r2", 0);
        // a lone player in a room never gets a verdict, and different rooms are not mixed
        for f in 0..40 {
            assert!(w.send(addr(1), Packet::Crc { frame: f, crc: 1, host: false }, 1).is_empty());
            assert!(w.send(addr(2), Packet::Crc { frame: f, crc: 2, host: false }, 1).is_empty());
        }
        assert!(w.s.sync["r1"].frames.len() <= SYNC_FRAMES_KEPT);
        // a diverged game gets a few verdicts, not an endless stream
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        let mut sent = 0;
        for f in 0..20 {
            w.send(addr(1), Packet::Crc { frame: f, crc: 1, host: false }, 1);
            sent += w.send(addr(2), Packet::Crc { frame: f, crc: 2, host: false }, 1).len();
        }
        assert_eq!(sent, 2 * SYNC_VERDICTS_PER_ROOM as usize);
        // leaving a room clears what it had reported
        w.send(addr(1), Packet::Leave, 2);
        w.send(addr(2), Packet::Leave, 2);
        assert!(w.s.sync.is_empty());
    }

    #[test]
    fn the_host_is_the_master() {
        let mut w = World::standard();
        let (host, guest) = (addr(1), addr(2));
        w.quick(host, "AAA", "r", 0);
        w.quick(guest, "BBB", "r", 0);
        // two players who differ: with the host flagged, the guest is the one out of sync, for certain
        w.send(host, Packet::Crc { frame: 100, crc: 1, host: true }, 1);
        let out = w.send(guest, Packet::Crc { frame: 100, crc: 2, host: false }, 1);
        let Packet::Desync(v) = &out[0].1 else { panic!("{out:?}") };
        assert!(v.certain);
        assert_eq!(v.host, Some([10, 77, 0, 1]));
        assert_eq!(v.players.iter().map(|e| (e.vip, e.odd)).collect::<Vec<_>>(), [([10, 77, 0, 1], false), ([10, 77, 0, 2], true)]);
        // the host wins even against a majority: the master's simulation is the reference
        let mut w = World::standard();
        w.quick(host, "AAA", "r", 0);
        w.quick(guest, "BBB", "r", 0);
        w.quick(addr(3), "DDD", "r", 0);
        w.send(guest, Packet::Crc { frame: 100, crc: 9, host: false }, 1);
        w.send(addr(3), Packet::Crc { frame: 100, crc: 9, host: false }, 1);
        let out = w.send(host, Packet::Crc { frame: 100, crc: 1, host: true }, 1);
        let Packet::Desync(v) = &out[0].1 else { panic!() };
        assert_eq!(v.players.iter().filter(|e| e.odd).count(), 2);
        // two players both claiming to be the host cancel out: back to majority rules (a tie of two is not certain)
        let mut w = World::standard();
        w.quick(host, "AAA", "r", 0);
        w.quick(guest, "BBB", "r", 0);
        w.send(host, Packet::Crc { frame: 100, crc: 1, host: true }, 1);
        let out = w.send(guest, Packet::Crc { frame: 100, crc: 2, host: true }, 1);
        let Packet::Desync(v) = &out[0].1 else { panic!() };
        assert_eq!((v.certain, v.host), (false, None));
    }

    #[test]
    fn a_previous_games_unfinished_frame_does_not_cry_desync_in_the_next_game() {
        let mut w = World::standard();
        let (a, b) = (addr(1), addr(2));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        // the previous game: A reports frame 400 but B's report never arrives (a lost packet, a crash, a quit)
        assert!(w.send(a, Packet::Crc { frame: 400, crc: 0x5634FA48, host: false }, 1).is_empty());
        // the next game restarts at frame 0: that purges A's leftover and the room compares fresh reports only.
        // B's fresh frame 400 arriving first must still not pair with anything stale.
        assert!(w.send(a, Packet::Crc { frame: 0, crc: 11, host: false }, 2).is_empty());
        assert!(w.send(b, Packet::Crc { frame: 0, crc: 11, host: false }, 2).is_empty());
        assert!(w.send(b, Packet::Crc { frame: 400, crc: 0xC3031C91, host: true }, 3).is_empty(), "still waiting for A, not pairing with the old game");
        assert!(w.send(a, Packet::Crc { frame: 400, crc: 0xC3031C91, host: false }, 3).is_empty());
        assert!(w.s.sync["r"].frames.is_empty());
        assert_eq!(w.s.sync["r"].agreed, 2);
    }

    #[test]
    fn a_repeated_frame_with_another_checksum_starts_a_new_game() {
        let mut w = World::standard();
        let (a, b) = (addr(1), addr(2));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        // the previous game died with A's reports for frames 0 and 100 in and B's missing
        assert!(w.send(a, Packet::Crc { frame: 0, crc: 7, host: false }, 1).is_empty());
        assert!(w.send(a, Packet::Crc { frame: 100, crc: 70, host: false }, 1).is_empty());
        // the next game reports frame 0 again with its own checksum: a new game, not a disagreement,
        // and A's leftover frame 100 must go with it
        assert!(w.send(a, Packet::Crc { frame: 0, crc: 9, host: false }, 2).is_empty());
        assert!(w.send(b, Packet::Crc { frame: 0, crc: 9, host: false }, 2).is_empty());
        assert!(w.send(b, Packet::Crc { frame: 100, crc: 90, host: false }, 3).is_empty());
        assert!(w.send(a, Packet::Crc { frame: 100, crc: 90, host: false }, 3).is_empty());
        assert!(w.s.sync["r"].frames.is_empty());
        assert_eq!(w.s.sync["r"].agreed, 2);
    }

    #[test]
    fn a_repeated_report_of_the_same_game_is_not_a_new_game() {
        let mut w = World::standard();
        let (a, b) = (addr(1), addr(2));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        w.send(a, Packet::Crc { frame: 100, crc: 7, host: false }, 1);
        w.send(b, Packet::Crc { frame: 100, crc: 7, host: false }, 1);
        assert_eq!(w.s.sync["r"].agreed, 1);
        // the same report arrives again (a duplicate): the budget and the agreement stand, nothing is compared alone
        assert!(w.send(a, Packet::Crc { frame: 100, crc: 7, host: false }, 2).is_empty());
        assert_eq!((w.s.sync["r"].agreed, w.s.sync["r"].verdicts), (1, 0));
    }

    #[test]
    fn the_verdict_budget_renews_with_each_game() {
        let mut w = World::standard();
        let (a, b) = (addr(1), addr(2));
        w.quick(a, "AAA", "r", 0);
        w.quick(b, "BBB", "r", 0);
        // three divergences use the room's verdict budget up; the fourth is not reported
        for f in [10, 20, 30] {
            w.send(a, Packet::Crc { frame: f, crc: 1, host: false }, 1);
            assert_eq!(w.send(b, Packet::Crc { frame: f, crc: 2, host: false }, 1).len(), 2);
        }
        w.send(a, Packet::Crc { frame: 40, crc: 1, host: false }, 1);
        assert!(w.send(b, Packet::Crc { frame: 40, crc: 2, host: false }, 1).is_empty());
        // a new game restarts the frames and renews the budget: its divergences are reported again
        assert!(w.send(a, Packet::Crc { frame: 0, crc: 5, host: false }, 2).is_empty());
        assert!(w.send(b, Packet::Crc { frame: 0, crc: 5, host: false }, 2).is_empty());
        w.send(a, Packet::Crc { frame: 50, crc: 1, host: false }, 3);
        assert_eq!(w.send(b, Packet::Crc { frame: 50, crc: 2, host: false }, 3).len(), 2);
    }

    // ---- what a hostile player or a spoofed sender can do -------------------------------------------------------

    /// A first message as an eavesdropper records it, sent by `from`, and the server's answer to the real client.
    fn recorded_join(w: &mut World, from: SocketAddr, first: &Packet, now: u64) -> Vec<u8> {
        let (cookie, _) = w.challenge(from, now);
        let (msg, pending) = secure::client_start(&w.s.public_key(), first, &cookie).unwrap();
        let wire = Wire::Hs1 { cookie, msg }.encode();
        let out = w.s.handle(from, &wire, now);
        let Some(Wire::Hs2 { msg }) = Wire::decode(&out[0].1) else { panic!() };
        let (reply, crypto) = pending.finish(&msg).unwrap();
        if matches!(reply, Packet::Welcome { .. }) {
            w.clients.insert(from, crypto);
        }
        wire
    }
    /// Does the relay still understand this client?
    fn alive(w: &mut World, a: SocketAddr, now: u64) -> bool {
        let wire = Wire::Transport { data: w.clients[&a].seal(&Packet::Ping) }.encode();
        !w.s.handle(a, &wire, now).is_empty()
    }

    #[test]
    fn replayed_hello_from_the_victims_own_address_does_not_end_the_session() {
        let mut w = World::standard();
        let hello1 = recorded_join(&mut w, addr(1), &hello("AAA", "r", ""), 0);
        assert!(alive(&mut w, addr(1), 20));
        w.s.expire(21);
        w.s.handle(addr(1), &hello1, 21); // spoofed source, cookie still valid, reply cache expired
        assert!(alive(&mut w, addr(1), 22), "one replayed datagram ended a live session");
    }

    #[test]
    fn replayed_register_then_hello_does_not_end_the_session_at_once() {
        let mut w = World::standard();
        let reg = recorded_join(&mut w, addr(1), &Packet::Register, 0);
        let hello1 = recorded_join(&mut w, addr(1), &hello("AAA", "r", ""), 0);
        w.s.handle(addr(1), &reg, 1); // overwrites the only cache slot of this address
        w.s.handle(addr(1), &hello1, 1);
        assert!(alive(&mut w, addr(1), 2));
    }

    #[test]
    fn replayed_hello_from_the_old_address_does_not_steal_the_session_back() {
        let mut w = World::standard();
        let old = recorded_join(&mut w, addr(1), &hello("AAA", "r", ""), 0);
        w.quick(addr(2), "AAA", "r", 5); // the player's network changed
        w.s.handle(addr(1), &old, 6);
        assert!(alive(&mut w, addr(2), 7));
    }

    #[test]
    fn a_cookie_is_only_good_for_the_port_it_was_sent_to() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        // The attacker shares the victim's IP (NAT, VPN, same host), gets a cookie on its own port, and spoofs the victim's.
        let (cookie, _) = w.challenge(addr(666), 1);
        let (msg, _) = secure::client_start(&w.s.public_key(), &hello("BBB", "r", "wrong"), &cookie).unwrap();
        w.s.handle(addr(1), &Wire::Hs1 { cookie, msg }.encode(), 1);
        assert!(alive(&mut w, addr(1), 2), "a failed join by someone else removed the victim's session");
    }

    #[test]
    fn a_refused_join_leaves_the_existing_session_alone() {
        let mut w = World::standard();
        w.welcome(addr(9), hello("BBB", "locked", "pw"), 0);
        w.quick(addr(1), "AAA", "r", 0);
        assert_eq!(w.join(addr(1), hello("AAA", "locked", "nope"), 1), Packet::Reject(Reason::WrongPassword));
        assert!(alive(&mut w, addr(1), 2));
    }

    #[test]
    fn forged_datagrams_do_not_use_up_a_sessions_allowance() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        for t in 1..=SESSION_TIMEOUT_SECS {
            for _ in 0..SESSION_PACKETS_PER_SEC {
                w.s.handle(addr(1), &[25, 0], t); // two bytes, spoofed source
            }
            let wire = Wire::Transport { data: w.clients[&addr(1)].seal(&Packet::Ping) }.encode();
            w.s.handle(addr(1), &wire, t);
        }
        w.s.expire(SESSION_TIMEOUT_SECS);
        assert_eq!(w.s.sessions.len(), 1, "a talking player was timed out by 1.2 kB/s of forged datagrams");
    }

    #[test]
    fn seniority_does_not_follow_a_player_into_another_room() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "parking", 0);
        w.quick(addr(2), "BBB", "victims", 100_000);
        w.quick(addr(3), "AAA", "victims", 100_001); // same serial, other port, other room
        let master = |w: &mut World, a| w.send(a, Packet::Ping, 100_002).iter().any(|(_, p)| matches!(p, Packet::Room { master: true, .. }));
        assert!(!master(&mut w, addr(3)), "the newcomer is master");
        assert!(master(&mut w, addr(2)));
    }

    #[test]
    fn a_master_who_rejoins_from_the_same_address_stays_master() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 1);
        w.quick(addr(1), "AAA", "r", 10); // what the agent does after 8 s of silence: same socket
        let master = |w: &mut World, a| w.send(a, Packet::Ping, 11).iter().any(|(_, p)| matches!(p, Packet::Room { master: true, .. }));
        assert!(master(&mut w, addr(1)));
    }

    #[test]
    fn one_player_cannot_flood_the_operator_log() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.s.take_events();
        let mut lines = 0;
        for i in 0..SESSION_PACKETS_PER_SEC {
            w.send(addr(1), Packet::SetAi { level: 1 + (i % 2) as u8 }, 1);
            lines += w.s.take_events().len(); // main drains after every datagram
        }
        assert!(lines <= 20, "{lines} log lines in one second from one session");
    }

    #[test]
    fn the_verdict_budget_cannot_be_renewed_at_will() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        w.s.take_events();
        let mut verdicts = 0;
        for i in 0..100u32 {
            let f = 1000 - i; // every report is "a new game"
            w.send(addr(1), Packet::Crc { frame: f, crc: 1, host: false }, 1);
            verdicts += w.send(addr(2), Packet::Crc { frame: f, crc: 2, host: true }, 1).len() / 2;
            w.s.take_events();
        }
        assert!(verdicts <= 2 * SYNC_VERDICTS_PER_ROOM as usize, "{verdicts} verdicts in one second");
    }

    #[test]
    fn one_player_cannot_blind_the_desync_referee() {
        let mut w = World::standard();
        w.quick(addr(1), "AAA", "r", 0);
        w.quick(addr(2), "BBB", "r", 0);
        w.quick(addr(3), "DDD", "r", 0);
        for i in 0..SYNC_FRAMES_KEPT as u32 {
            w.send(addr(3), Packet::Crc { frame: u32::MAX - SYNC_FRAMES_KEPT as u32 + i, crc: 0, host: false }, 1);
        }
        w.send(addr(3), Packet::Leave, 2); // gone, but its reports stay
        w.send(addr(1), Packet::Crc { frame: 100, crc: 1, host: true }, 3);
        assert_eq!(w.send(addr(2), Packet::Crc { frame: 100, crc: 2, host: false }, 3).len(), 2, "a real desync goes unreported");
    }

    #[test]
    fn a_hand_written_serial_cannot_crash_the_server() {
        let mut w = World::new("a\u{fc}11x friend\n");
        w.quick(addr(1), "a\u{fc}11x", "r", 0);
    }

    #[test]
    fn sixteen_addresses_cannot_fill_every_room() {
        let list: String = (0..=MAX_ROOMS).map(|i| format!("S{i}\n")).collect();
        let mut w = World::new(&list);
        for i in 0..MAX_ROOMS {
            w.join(addr_from(&format!("198.51.100.{}", i / SESSIONS_PER_IP), 1000 + i as u16), hello(&format!("S{i}"), &format!("junk{i}"), ""), (i as u64 % 2) * 60);
        }
        let r = w.join(addr_from("203.0.113.1", 1), hello(&format!("S{MAX_ROOMS}"), "friends", ""), 61);
        assert!(matches!(r, Packet::Welcome { .. }), "{r:?} with {} rooms", w.s.room_count());
    }

    #[test]
    fn garbage_from_a_shared_address_does_not_stop_others_joining() {
        let mut w = World::standard();
        let (cookie, _) = w.challenge(addr(666), 0);
        for _ in 0..HANDSHAKES_PER_MIN {
            w.s.handle(addr(666), &Wire::Hs1 { cookie, msg: vec![1; 80] }.encode(), 0);
        }
        assert!(w.handshake(addr(1), &hello("AAA", "r", ""), 1).is_some());
    }

    #[test]
    fn unanswered_offers_do_not_use_up_the_rooms_hourly_map_budget() {
        let mut w = map_world("AAA\nBBB\nDDD\nEEE\n");
        let v: Vec<Vip> = ["AAA", "BBB", "DDD", "EEE"].iter().enumerate().map(|(i, s)| w.quick(addr(i as u16 + 1), s, "r", 0)).collect();
        for p in 1..=3u16 {
            for i in 0..8 {
                assert_eq!(w.send(addr(p), map(v[3], offer(i, MAX_MAP_BYTES)), 1).len(), 1);
                w.send(addr(p), map(v[3], MapMsg::Cancel { id: i }), 1); // no byte of map was sent
            }
        }
        let got = w.send(addr(4), map(v[0], offer(99, 1000)), 2);
        assert_eq!(got[0].0, addr(1), "{got:?}");
    }

    // ---- map sharing -----------------------------------------------------------------------------------------

    fn map(vip: Vip, msg: MapMsg) -> Packet {
        Packet::Map { vip, msg }
    }
    fn offer(id: u32, size: u32) -> MapMsg {
        MapMsg::Offer { id, game: 0, master: true, size, players: 2, hash: [id as u8; 32], name: "Tournament Desert".into() }
    }
    fn chunk(id: u32, seq: u32, size: u32) -> MapMsg {
        MapMsg::Data { id, seq, bytes: vec![seq as u8; generals_proto::map_chunk_len(size, seq)] }
    }
    /// A room of `n` players with serials AAA, BBB, DDD, EEE... on addresses 1..=n; returns their virtual addresses.
    fn room_of(w: &mut World, name: &str, n: usize) -> Vec<Vip> {
        ["AAA", "BBB", "DDD", "EEE", "FFF", "GGG"].iter().take(n).enumerate().map(|(i, s)| w.quick(addr(1 + i as u16), s, name, 0)).collect()
    }
    fn map_world(serials: &str) -> World {
        World::new(serials)
    }
    const SERIALS: &str = "AAA\nBBB\nDDD\nEEE\nFFF\nGGG\nHHH\nIII\n";

    #[test]
    fn presence_reaches_the_room_with_the_servers_word_on_who_is_master_and_the_relay_says_it_can_share() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 3);
        // B claims to be the master: the server's own knowledge replaces the claim
        let got = w.send(addr(2), map([0; 4], MapMsg::Hi { game: 1, master: true, name: "Sam".into() }), 1);
        let mut to_others: Vec<_> = got.iter().filter(|(a, _)| *a != addr(2)).cloned().collect();
        to_others.sort_by_key(|o| o.0);
        assert_eq!(to_others, vec![(addr(1), map(v[1], MapMsg::Hi { game: 1, master: false, name: "Sam".into() })), (addr(3), map(v[1], MapMsg::Hi { game: 1, master: false, name: "Sam".into() }))]);
        assert!(got.contains(&(addr(2), map([0; 4], MapMsg::Caps { proto: MAP_PROTO, max_bytes: MAX_MAP_BYTES }))), "the sender learns this relay shares maps");
        // the first player really is the master
        let got = w.send(addr(1), map([0; 4], MapMsg::Hi { game: 0, master: false, name: "Dana".into() }), 1);
        assert!(got.contains(&(addr(2), map(v[0], MapMsg::Hi { game: 0, master: true, name: "Dana".into() }))));
        // presence is passed on at most every couple of seconds per player
        assert!(w.send(addr(2), map([0; 4], MapMsg::Hi { game: 1, master: false, name: "Sam".into() }), 2).is_empty());
        assert!(!w.send(addr(2), map([0; 4], MapMsg::Hi { game: 1, master: false, name: "Sam".into() }), 3).is_empty());
        // a client cannot speak as the server
        assert!(w.send(addr(2), map([0; 4], MapMsg::Caps { proto: 9, max_bytes: 1 }), 9).is_empty());
    }

    #[test]
    fn a_transfer_goes_offer_accept_chunks_acks_end_and_nothing_flows_before_the_receiver_agreed() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 3);
        let size = 2000; // three chunks: 900, 900, 200
        // the offer reaches only the player it is for, and says who sent it and whether they are the master
        let got = w.send(addr(1), map(v[1], offer(5, size)), 1);
        assert_eq!(got, vec![(addr(2), map(v[0], offer(5, size)))]);
        let got = w.send(addr(2), map(v[0], offer(6, size)), 1); // B is not the master but says so (offer() claims it)
        assert_eq!(got, vec![(addr(1), map(v[1], MapMsg::Offer { id: 6, game: 0, master: false, size, players: 2, hash: [6; 32], name: "Tournament Desert".into() }))], "a lie about being master is overwritten");
        assert!(w.send(addr(1), map(v[1], MapMsg::Cancel { id: 6 }), 2).is_empty(), "A cannot cancel B's transfer");
        assert_eq!(w.send(addr(2), map(v[0], MapMsg::Cancel { id: 6 }), 2).len(), 1);
        // data before the accept is dropped
        assert!(w.send(addr(1), map(v[1], chunk(5, 0, size)), 2).is_empty());
        // an accept from the wrong player does nothing; the right one reaches the sender
        assert!(w.send(addr(3), map(v[0], MapMsg::Accept { id: 5 }), 2).is_empty());
        assert_eq!(w.send(addr(2), map(v[0], MapMsg::Accept { id: 5 }), 2), vec![(addr(1), map(v[1], MapMsg::Accept { id: 5 }))]);
        assert!(w.send(addr(2), map(v[0], MapMsg::Accept { id: 5 }), 2).is_empty(), "a second accept is not passed on");
        for seq in 0..3 {
            assert_eq!(w.send(addr(1), map(v[1], chunk(5, seq, size)), 3), vec![(addr(2), map(v[0], chunk(5, seq, size)))]);
        }
        assert_eq!(w.send(addr(2), map(v[0], MapMsg::Ack { id: 5, next: 3 }), 3), vec![(addr(1), map(v[1], MapMsg::Ack { id: 5, next: 3 }))]);
        assert!(w.send(addr(2), map(v[0], MapMsg::Ack { id: 5, next: 4 }), 3).is_empty(), "an ack past the last chunk");
        // a player who is not in the transfer cannot feed it, end it, or cancel it
        assert!(w.send(addr(3), map(v[1], chunk(5, 0, size)), 3).is_empty());
        assert!(w.send(addr(3), map(v[0], MapMsg::End { id: 5, code: 0 }), 3).is_empty());
        assert!(w.send(addr(3), map(v[1], MapMsg::Cancel { id: 5 }), 3).is_empty());
        assert_eq!(w.send(addr(2), map(v[0], MapMsg::End { id: 5, code: map_end::DELIVERED }), 4), vec![(addr(1), map(v[1], MapMsg::End { id: 5, code: map_end::DELIVERED }))]);
        // finished: nothing more passes, and the id is free again
        assert!(w.send(addr(1), map(v[1], chunk(5, 0, size)), 4).is_empty());
        assert!(w.send(addr(2), map(v[0], MapMsg::Accept { id: 5 }), 4).is_empty());
        assert_eq!(w.send(addr(1), map(v[1], offer(5, size)), 5).len(), 1);
    }

    #[test]
    fn chunks_must_be_the_size_the_offer_promised() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 2);
        w.send(addr(1), map(v[1], offer(1, 2000)), 1);
        w.send(addr(2), map(v[0], MapMsg::Accept { id: 1 }), 1);
        let d = |seq: u32, n: usize| map(v[1], MapMsg::Data { id: 1, seq, bytes: vec![0; n] });
        assert!(w.send(addr(1), d(3, 200), 2).is_empty(), "past the last chunk");
        assert!(w.send(addr(1), d(0, 899), 2).is_empty(), "short");
        assert!(w.send(addr(1), d(2, 900), 2).is_empty(), "the last chunk is 200 bytes");
        assert!(w.send(addr(1), d(0, generals_proto::MAP_CHUNK + 1), 2).is_empty(), "longer than a chunk");
        assert!(w.send(addr(1), d(u32::MAX, 900), 2).is_empty());
        assert_eq!(w.send(addr(1), d(2, 200), 2).len(), 1);
        // a sender cannot make the relay carry far more than the map: repeats are allowed only up to a small allowance
        let sent = (0..400).filter(|i| !w.send(addr(1), d(0, 900), 10 + i / 300).is_empty()).count();
        assert!(sent > 50 && sent < 100, "{sent}");
    }

    #[test]
    fn offers_that_are_too_big_or_for_nobody_are_refused_and_never_stored() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 2);
        // over the cap: the packet does not even decode, so nobody hears anything
        assert!(w.send(addr(1), map(v[1], offer(1, MAX_MAP_BYTES + 1)), 1).is_empty());
        assert!(w.send(addr(1), map(v[1], offer(1, 0)), 1).is_empty());
        // an address nobody has: the sender is told no, in the voice of that address
        assert_eq!(w.send(addr(1), map([10, 77, 0, 77], offer(2, 1000)), 1), vec![(addr(1), map([10, 77, 0, 77], MapMsg::End { id: 2, code: map_end::REFUSED }))]);
        // yourself
        assert_eq!(w.send(addr(1), map(v[0], offer(3, 1000)), 1), vec![(addr(1), map(v[0], MapMsg::End { id: 3, code: map_end::REFUSED }))]);
        // the biggest allowed one
        assert_eq!(w.send(addr(1), map(v[1], offer(4, MAX_MAP_BYTES)), 1).len(), 1);
    }

    #[test]
    fn rooms_are_isolated_even_when_their_virtual_addresses_are_the_same() {
        let mut w = map_world(SERIALS);
        let a = room_of(&mut w, "one", 2); // addresses 1, 2: vips .1 .2
        let b: Vec<Vip> = [("DDD", 11u16), ("EEE", 12)].iter().map(|(s, p)| w.quick(addr(*p), s, "two", 0)).collect();
        assert_eq!(a, b, "both rooms hand out .1 and .2");
        // A (room one) offers to .2: only room one's player hears it
        assert_eq!(w.recipients(addr(1), map(a[1], offer(1, 1000)), 1), vec![addr(2)]);
        // room two's player at .2 cannot accept it, nor feed or end it
        assert!(w.send(addr(12), map(a[0], MapMsg::Accept { id: 1 }), 2).is_empty());
        assert!(w.send(addr(12), map(a[0], MapMsg::End { id: 1, code: 0 }), 2).is_empty());
        w.send(addr(2), map(a[0], MapMsg::Accept { id: 1 }), 2);
        assert!(w.send(addr(11), map(a[1], chunk(1, 0, 1000)), 3).is_empty(), "room two's .1 is not the sender");
        assert_eq!(w.recipients(addr(1), map(a[1], chunk(1, 0, 1000)), 3), vec![addr(2)]);
        // presence stays in the room
        assert_eq!(w.recipients(addr(11), map([0; 4], MapMsg::Hi { game: 0, master: false, name: "x".into() }), 3).into_iter().filter(|a| *a != addr(11)).collect::<Vec<_>>(), vec![addr(12)]);
    }

    #[test]
    fn the_number_of_open_transfers_is_capped_per_pair_sender_and_receiver() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 6);
        // one open transfer per pair
        assert_eq!(w.send(addr(1), map(v[1], offer(1, 1000)), 1).len(), 1);
        assert_eq!(w.send(addr(1), map(v[1], offer(2, 1000)), 1), vec![(addr(1), map(v[1], MapMsg::End { id: 2, code: map_end::REFUSED }))]);
        // four open from one sender, the fifth is refused
        for (i, to) in [2usize, 3, 4].iter().enumerate() {
            assert_eq!(w.send(addr(1), map(v[*to], offer(10 + i as u32, 1000)), 2).len(), 1);
        }
        assert_eq!(w.send(addr(1), map(v[5], offer(20, 1000)), 3)[0].1, map(v[5], MapMsg::End { id: 20, code: map_end::REFUSED }));
        // four open at one receiver
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 6);
        for i in 1..5 {
            assert_eq!(w.send(addr(1 + i as u16), map(v[0], offer(1, 1000)), 1 + i as u64).len(), 1);
        }
        assert_eq!(w.send(addr(6), map(v[0], offer(1, 1000)), 9)[0].0, addr(6), "the fifth sender is told no");
    }

    #[test]
    fn offers_are_budgeted_per_player_and_per_room_per_hour() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 5);
        let per = (MAP_BYTES_PER_HOUR_PLAYER / MAX_MAP_BYTES as u64) as usize;
        let mut now = 1;
        let offer_and_accept = |w: &mut World, from: u16, id: u32, now: &mut u64| {
            *now += 1;
            let got = w.send(addr(from), map(v[4], offer(id, MAX_MAP_BYTES)), *now);
            let passed = got.iter().any(|(a, _)| *a == addr(5));
            if passed {
                w.send(addr(5), map(v[from as usize - 1], MapMsg::Accept { id }), *now);
                w.send(addr(5), map(v[from as usize - 1], MapMsg::End { id, code: map_end::DELIVERED }), *now);
            }
            passed
        };
        for i in 0..per {
            assert!(offer_and_accept(&mut w, 1, i as u32, &mut now), "offer {i}");
        }
        assert!(!offer_and_accept(&mut w, 1, 99, &mut now), "this player used their hour");
        // others still have theirs, until the room's budget is gone
        let players_in_room_budget = (MAP_BYTES_PER_HOUR_ROOM / MAP_BYTES_PER_HOUR_PLAYER) as u16; // 3, the first of them used up already
        for p in 2..=players_in_room_budget {
            for i in 0..per {
                assert!(offer_and_accept(&mut w, p, i as u32, &mut now), "player {p} offer {i}");
            }
        }
        assert!(!offer_and_accept(&mut w, players_in_room_budget + 1, 1, &mut now), "the room's budget is used up");
        // an hour later the budgets are fresh
        now += 3700;
        for p in 1..=5 {
            w.send(addr(p), Packet::Ping, now); // keep the sessions alive in the test's clock
        }
        w.s.expire(now);
        assert!(offer_and_accept(&mut w, 1, 200, &mut now));
    }

    #[test]
    fn a_transfer_ends_when_it_goes_quiet_or_a_player_leaves() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 3);
        w.send(addr(1), map(v[1], offer(1, 1000)), 1);
        w.send(addr(2), map(v[0], MapMsg::Accept { id: 1 }), 1);
        assert_eq!(w.send(addr(1), map(v[1], chunk(1, 0, 1000)), 5).len(), 1);
        w.send(addr(1), Packet::Ping, 34); // sessions stay up, the transfer was silent for 30 s
        w.send(addr(2), Packet::Ping, 34);
        w.send(addr(3), Packet::Ping, 34);
        w.s.expire(36);
        assert!(w.send(addr(1), map(v[1], chunk(1, 0, 1000)), 36).is_empty(), "idle transfers are forgotten");
        // an unanswered offer is kept for a person to answer, but not for ever
        w.send(addr(1), map(v[1], offer(2, 1000)), 40);
        for a in 1..=3 {
            w.send(addr(a), Packet::Ping, 100);
        }
        w.s.expire(100);
        assert!(!w.send(addr(2), map(v[0], MapMsg::Accept { id: 2 }), 101).is_empty(), "still waiting after a minute");
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 3);
        w.send(addr(1), map(v[1], offer(2, 1000)), 1);
        for a in 1..=3 {
            w.send(addr(a), Packet::Ping, 200);
        }
        w.s.expire(200);
        assert!(w.send(addr(2), map(v[0], MapMsg::Accept { id: 2 }), 200).is_empty(), "an offer nobody answered for three minutes is gone");
        // the receiver leaves: the sender's data stops, and the transfer is gone for good
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 3);
        w.send(addr(1), map(v[1], offer(1, 1000)), 1);
        w.send(addr(2), map(v[0], MapMsg::Accept { id: 1 }), 1);
        w.send(addr(2), Packet::Leave, 2);
        assert!(w.send(addr(1), map(v[1], chunk(1, 0, 1000)), 3).is_empty());
        // someone else takes the same virtual address: they do not inherit the transfer
        let v2 = w.quick(addr(9), "HHH", "r", 4);
        assert_eq!(v2, v[1], "the freed address is handed out again");
        assert!(w.send(addr(9), map(v[0], MapMsg::Accept { id: 1 }), 5).is_empty());
        assert!(w.send(addr(1), map(v[1], chunk(1, 0, 1000)), 5).is_empty());
    }

    #[test]
    fn the_whole_relay_has_a_map_byte_budget_per_second() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 2);
        w.send(addr(1), map(v[1], offer(1, 4000)), 1);
        w.send(addr(2), map(v[0], MapMsg::Accept { id: 1 }), 1);
        w.s.map_bucket = (10, 1000); // nearly empty: one chunk's worth
        assert_eq!(w.send(addr(1), map(v[1], chunk(1, 0, 4000)), 10).len(), 1);
        assert!(w.send(addr(1), map(v[1], chunk(1, 1, 4000)), 10).is_empty(), "dropped: the sender repeats it later");
        assert_eq!(w.send(addr(1), map(v[1], chunk(1, 1, 4000)), 11).len(), 1, "the bucket refills each second");
    }

    #[test]
    fn map_messages_are_rate_capped_per_session_and_a_flood_does_not_hurt_the_game() {
        let mut w = map_world(SERIALS);
        let v = room_of(&mut w, "r", 2);
        w.send(addr(1), map(v[1], offer(1, MAX_MAP_BYTES)), 1);
        w.send(addr(2), map(v[0], MapMsg::Accept { id: 1 }), 1);
        // control messages are capped per second: after MAP_CTL_PER_SEC the rest of that second is ignored
        for i in 0..MAP_CTL_PER_SEC + 20 {
            w.send(addr(1), map(v[1], MapMsg::Cancel { id: 1000 + i }), 5);
        }
        assert_eq!(w.s.sessions[&addr(1)].map_ctl, MAP_CTL_PER_SEC);
        let v3 = w.quick(addr(3), "DDD", "r", 5);
        assert!(w.send(addr(1), map(v3, offer(50, 1000)), 5).is_empty(), "over the cap this second");
        assert_eq!(w.send(addr(1), map(v3, offer(50, 1000)), 6).len(), 1, "fine the next second");
        // data has its own allowance, and the session's packet counters apply on top
        let sent = (0..MAP_DATA_PER_SEC + 50).filter(|_| !w.send(addr(1), map(v[1], chunk(1, 0, MAX_MAP_BYTES)), 7).is_empty()).count();
        assert!(sent as u32 <= MAP_DATA_PER_SEC && sent > 100, "{sent}");
        // the game's own traffic is unaffected by the map flood (the room has two other players)
        assert_eq!(w.send(addr(1), bcast(1), 7).len(), 2);
        // anything the relay does not understand about maps stays silent
        assert!(w.send(addr(1), map(v[1], MapMsg::Ack { id: 777, next: 1 }), 8).is_empty());
    }
}
