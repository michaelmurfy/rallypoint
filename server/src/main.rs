//! rallypoint-server [--serials FILE] [--bind ADDR] [--key FILE] <run | issue [label] | revoke SERIAL | list | key | health>
//! Settings come from the environment (see .env.example): ALLOWED_COUNTRIES, GEO_DIR, ALLOW_PRIVATE,
//! GENERALS_SERIALS, GENERALS_BIND, GENERALS_REGISTRATION, GENERALS_KEY.
use generals_proto::secure::{self, Key};
use generals_proto::Wire;
use generals_server::{format_serial, geo, os_random, Serials, Server};
use std::io::Write;
use std::path::Path;
use std::net::UdpSocket;
use std::time::{Duration, Instant, SystemTime};

/// The release this binary was built from (CI sets RALLYPOINT_VERSION), else the crate version.
fn version() -> &'static str {
    option_env!("RALLYPOINT_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// A line for the log. `eprintln!` panics when stderr is gone (a closed pipe, a full disk), which would end the relay.
macro_rules! log {
    ($($a:tt)*) => {{ let _ = writeln!(std::io::stderr(), $($a)*); }};
}

/// Options for a file only this user can read: serials and the server's key are secrets.
fn private_file() -> std::fs::OpenOptions {
    let mut o = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o
}

/// Write-then-rename, so a crash cannot leave a half-written file.
fn replace_file(path: &str, text: &str) -> std::io::Result<()> {
    let tmp = format!("{path}.tmp");
    let _ = std::fs::remove_file(&tmp); // left by a crash, perhaps readable by others
    let mut f = private_file().write(true).create_new(true).open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&tmp, path)
}

fn env(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| d.to_string())
}

/// Serial-file line for a label: single line, no control characters.
fn clean(label: &str) -> String {
    label.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

/// The server's identity: a key pair made on first start and kept (0600) next to the serials. Players pin the
/// public half on their first connection, so keep this file; losing it makes every player see a changed identity.
fn identity(path: &str) -> std::io::Result<(Key, Key)> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let mut parts = text.split_whitespace();
            if let (Some(private), Some(public)) = (parts.next().and_then(secure::from_hex), parts.next().and_then(secure::from_hex)) {
                return Ok((private, public));
            }
            return Err(std::io::Error::other(format!("{path} exists but is not a valid key file; fix or remove it")));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(std::io::Error::other(format!("cannot read the key file {path}: {e}"))), // never replace a key we could not read
    }
    let (private, public) = secure::generate_keypair();
    replace_file(path, &format!("{} {}\n", secure::to_hex(&private), secure::to_hex(&public)))?;
    Ok((private, public))
}

fn main() -> std::io::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("rallypoint-server {}", version());
        return Ok(());
    }
    let mut take = |flag: &str, default: &str| match args.iter().position(|a| a == flag) {
        Some(i) if i + 1 < args.len() => {
            args.remove(i);
            args.remove(i)
        }
        _ => default.to_string(),
    };
    let file = take("--serials", &env("GENERALS_SERIALS", "serials.txt"));
    let bind = take("--bind", &env("GENERALS_BIND", "0.0.0.0:7777"));
    let key_file = take("--key", &env("GENERALS_KEY", &format!("{}.key", file.trim_end_matches(".txt"))));
    let open = env("GENERALS_REGISTRATION", "open") != "closed";

    match args.first().map(String::as_str) {
        Some("issue") => {
            let serial = format_serial(os_random().ok_or_else(|| std::io::Error::other("no OS randomness"))?);
            let mut f = private_file().create(true).append(true).open(&file)?;
            writeln!(f, "{serial} {}", clean(&args[1..].join(" ")))?;
            println!("{serial}");
        }
        Some("revoke") if args.len() == 2 => {
            let s = &args[1];
            let text = read(&file);
            if !Serials::parse(&text).active.contains(s) {
                eprintln!("no active serial {s}");
                std::process::exit(1);
            }
            let out: Vec<String> = text
                .lines()
                .map(|l| if l.split_whitespace().next() == Some(s) { format!("!{l}") } else { l.to_string() })
                .collect();
            replace_file(&file, &(out.join("\n") + "\n"))?;
        }
        Some("list") => print!("{}", read(&file)),
        Some("key") => {
            let (_, public) = identity(&key_file)?;
            println!("identity {}\npublic key {}", secure::fingerprint(&public), secure::to_hex(&public));
        }
        // For the container's health check: exit 0 only if the server loop has been alive in the last 10 seconds.
        Some("health") => {
            let fresh = std::fs::metadata(heartbeat_file()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(10));
            if !fresh {
                eprintln!("the server loop has not reported in the last 10 seconds");
                std::process::exit(1);
            }
        }
        Some("run") => run(&file, &bind, open, &key_file)?,
        _ => eprintln!("usage: rallypoint-server [--serials FILE] [--bind ADDR] [--key FILE] <run | issue [label] | revoke SERIAL | list | key | health>"),
    }
    Ok(())
}

/// The file `run` touches once a second so `health` can tell a live server from a hung one.
fn heartbeat_file() -> String {
    env("HEALTH_FILE", "/tmp/rallypoint-alive")
}

fn run(file: &str, bind: &str, open: bool, key_file: &str) -> std::io::Result<()> {
    let sock = UdpSocket::bind(bind)?;
    sock.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut server = Server::new(Serials::parse(&read(file)));
    server.set_open(open);
    server.set_version(version());
    let (private, public) = identity(key_file)?;
    server.set_identity(private, public);
    log!("identity {} (players pin this the first time they connect; `rallypoint-server key` shows it)", secure::fingerprint(&public));

    // Optional country limit, e.g. ALLOWED_COUNTRIES=NZ,AU
    let countries: Vec<String> = env("ALLOWED_COUNTRIES", "").split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    if countries.is_empty() {
        log!("country limit: none");
    } else {
        // Off unless asked for. Behind Docker's userland proxy (IPv6 clients, some setups) every client appears to come from
        // the bridge gateway, 172.x, a "private" address: letting those through would let everyone past the country limit.
        let allow_private = env("ALLOW_PRIVATE", "false") == "true";
        if allow_private && Path::new("/.dockerenv").exists() {
            log!("country limit: ALLOW_PRIVATE=true inside Docker lets through anyone whose address Docker rewrites to its own (IPv6 clients, userland proxy)");
        }
        let (filter, warnings) = geo::load(Path::new(&env("GEO_DIR", "/data/geo")), &countries, allow_private);
        for w in warnings {
            log!("country limit: {w}");
        }
        log!("country limit: {}", countries.join(","));
        server.set_allow(Box::new(move |ip| filter.allows(ip)));
    }

    let mtime = || std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let mut seen: Option<SystemTime> = mtime();
    let start = Instant::now();
    let mut buf = [0u8; 2048];
    log!("rallypoint-server {} listening on {bind}, serials from {file}, sign-up {}", version(), if open { "open" } else { "closed" });
    // Reload when the serial file changed. Also done on every Hello, so a serial issued a moment ago works at once.
    let mut reload = |server: &mut Server| {
        let m = mtime();
        if m != seen {
            // Missing or unreadable for a moment: keep the serials we have. An empty list would disconnect everyone.
            if let Ok(text) = std::fs::read_to_string(file) {
                seen = m;
                server.set_serials(Serials::parse(&text));
            }
        }
    };
    // Housekeeping (expiry, reading the serial file) runs once a second, not once per datagram: a flood of
    // packets must not be able to make each one trigger a scan of every session or a stat() of the file.
    let (mut last_tick, mut last_hello_reload) = (u64::MAX, u64::MAX);
    // How long handling a datagram takes: a relay that stalls even briefly stalls every lockstep game through it.
    // One summary line a minute while there is traffic, and a line at once for anything slower than 5 ms.
    let mut load = Load::default();
    loop {
        let now = start.elapsed().as_secs();
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            {
                // A handshake may be a join with a serial issued a moment ago: look at the file first (once a second at most).
                if matches!(Wire::decode(&buf[..n]), Some(Wire::Hs1 { .. })) && last_hello_reload != now {
                    last_hello_reload = now;
                    reload(&mut server);
                }
                let began = Instant::now();
                let outs = server.handle(from, &buf[..n], now);
                if let Some(slow) = load.record(began.elapsed(), now) {
                    log!("[{}] slow: handling one datagram took {slow:.1} ms", uptime(now));
                }
                for (to, out) in outs {
                    // A failed send (unreachable peer, full buffer) must never take the server down.
                    let _ = sock.send_to(&out, to);
                }
                for line in server.take_events() {
                    log!("[{}] {line}", uptime(now));
                }
                // Persist auto-issued serials right away so a restart keeps them (and the reload below sees them).
                for s in server.take_new_serials() {
                    let saved = private_file().create(true).append(true).open(file).and_then(|mut f| writeln!(f, "{s} auto"));
                    if let Err(e) = saved {
                        log!("could not save a new serial to {file}: {e}"); // still valid until restart
                    }
                }
            }
        }
        if now != last_tick {
            last_tick = now;
            let _ = std::fs::write(heartbeat_file(), now.to_string());
            server.expire(now);
            for line in server.take_events() {
                log!("[{}] {line}", uptime(now));
            }
            reload(&mut server);
            if let Some(line) = load.minute(now) {
                log!("[{}] {line}", uptime(now));
            }
        }
    }
}

/// Handling-time figures for the datagrams of the current minute.
#[derive(Default)]
struct Load {
    since: u64,
    packets: u64,
    total_us: u128,
    max_us: u128,
}

impl Load {
    /// Counts one datagram; returns its time in ms when that is slow enough to report immediately.
    fn record(&mut self, took: Duration, now: u64) -> Option<f64> {
        if self.packets == 0 {
            self.since = now;
        }
        let us = took.as_micros();
        self.packets += 1;
        self.total_us += us;
        self.max_us = self.max_us.max(us);
        (us > 5_000).then(|| us as f64 / 1000.0)
    }

    /// The summary line once a minute has passed since the first datagram of the window, then starts a new window.
    fn minute(&mut self, now: u64) -> Option<String> {
        if self.packets == 0 || now.saturating_sub(self.since) < 60 {
            return None;
        }
        let line = format!("traffic: {} datagrams in {}s, handling average {} us, slowest {} us", self.packets, now - self.since, self.total_us / self.packets as u128, self.max_us);
        *self = Load::default();
        Some(line)
    }
}

/// Seconds since start as `1h02m03s`, for log lines (the container log adds wall-clock time).
fn uptime(s: u64) -> String {
    format!("{}h{:02}m{:02}s", s / 3600, s / 60 % 60, s % 60)
}
