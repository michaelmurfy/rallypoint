//! Two real agents and a relay in one process, then two copies of a program started with the Rallypoint tunnel
//! environment (`RA2_TUNNEL_ADDR`, `_ID`, `_TOKEN`, `_PEERS`, see `ra2/native/port/include/ra2port/rp_tunnel.h`).
//! The program is the native port's stand-in game (`ra2/native/tests/tunnel_test.sh`) or the real engine.
//!
//! ```text
//! cargo run -p generals-core --example ra2n_tunnel_run -- <program> [args...]
//! ```
//! With `--env-dir <dir>` as the first argument nothing is started: the two environments are written to
//! `<dir>/a.env` and `<dir>/b.env` (KEY=VALUE lines) and the relay and agents stay up for `RA2N_RUN_SECS` seconds
//! or until `<dir>/stop` exists, for `ra2/native/tests/lan_pair.py --tunnel-env-a/--tunnel-env-b`.
//! `RA2N_RUN_SECS` (default 20) is how long a real engine is left running; both children are then stopped.
//! Exit code 0 when both children exited 0 (the stand-in) or were still running at the end (the engine).
use generals_core::agent::{Agent, Status};
use generals_server::{Serials, Server};
use std::net::UdpSocket;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn spawn_relay(serials: &str) -> (String, Arc<AtomicBool>) {
    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    sock.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    let addr = sock.local_addr().unwrap().to_string();
    let stop = Arc::new(AtomicBool::new(false));
    let mut server = Server::new(Serials::parse(serials));
    server.set_open(true);
    let mut n = 0u64;
    server.set_rng(Box::new(move || {
        n += 1;
        Some(n.to_be_bytes())
    }));
    let s2 = stop.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        let mut buf = [0u8; 2048];
        while !s2.load(Ordering::Relaxed) {
            if let Ok((n, from)) = sock.recv_from(&mut buf) {
                for (to, out) in server.handle(from, &buf[..n], start.elapsed().as_secs()) {
                    let _ = sock.send_to(&out, to);
                }
            }
        }
    });
    (addr, stop)
}

fn wait_connected(a: &Agent) -> u8 {
    let t = Instant::now();
    loop {
        match a.status() {
            Status::Connected(v) => return v[3],
            Status::Rejected(r) => panic!("rejected {r}"),
            Status::Connecting if t.elapsed() > Duration::from_secs(10) => panic!("timed out"),
            Status::Connecting => std::thread::sleep(Duration::from_millis(40)),
        }
    }
}

fn main() {
    let mut cmd: Vec<String> = std::env::args().skip(1).collect();
    let env_dir = (cmd.first().map(String::as_str) == Some("--env-dir")).then(|| std::path::PathBuf::from(cmd.remove(1)));
    if env_dir.is_some() {
        cmd.remove(0);
    } else {
        assert!(!cmd.is_empty(), "usage: ra2n_tunnel_run <program> [args...] | --env-dir <dir>");
    }
    let secs: u64 = std::env::var("RA2N_RUN_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    // RA2N_AGENTS=3: three agents in the room (a three-player match), else two.
    let serials: &[&str] = if std::env::var("RA2N_AGENTS").as_deref() == Ok("3") {
        &["AAA", "BBB", "CCC"]
    } else {
        &["AAA", "BBB"]
    };
    let (server, stop) = spawn_relay(&serials.join("\n"));
    let agents: Vec<Agent> = serials.iter().map(|s| Agent::start(&server, s, "ra2:tunnel", "pw", None).expect("agent")).collect();
    let ids: Vec<u8> = agents.iter().map(wait_connected).collect();
    eprintln!("relay {server}: ids {}", ids.iter().map(u8::to_string).collect::<Vec<_>>().join(" "));
    let hex = |t: [u8; 16]| t.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let mut children = Vec::new();
    let names = ["a", "b", "c"];
    for (n, (agent, id)) in agents.iter().zip(ids.iter()).enumerate() {
        let peers: Vec<String> = ids.iter().filter(|i| *i != id).map(u8::to_string).collect();
        let token = agent.arm_tunnel();
        if let Some(dir) = &env_dir {
            let body = format!("RA2_TUNNEL_ADDR=127.0.0.1:{}\nRA2_TUNNEL_ID={id}\nRA2_TUNNEL_TOKEN={}\nRA2_TUNNEL_PEERS={}\n", agent.tunnel_port(), hex(token), peers.join(","));
            std::fs::write(dir.join(format!("{}.env", names[n])), body).expect("write env");
            continue;
        }
        let child = Command::new(&cmd[0])
            .args(&cmd[1..])
            .env("RA2_TUNNEL_ADDR", format!("127.0.0.1:{}", agent.tunnel_port()))
            .env("RA2_TUNNEL_ID", id.to_string())
            .env("RA2_TUNNEL_TOKEN", hex(token))
            .env("RA2_TUNNEL_PEERS", peers.join(","))
            .env("RA2_NATIVE_NET_LOG", "")
            .spawn()
            .expect("spawn");
        children.push((*id, child));
    }
    if let Some(dir) = &env_dir {
        eprintln!("environments in {}; waiting up to {secs} s (or until {}/stop exists)", dir.display(), dir.display());
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end && !dir.join("stop").exists() {
            std::thread::sleep(Duration::from_millis(200));
        }
        let diag: Vec<String> = agents.iter().zip(ids.iter()).map(|(a, i)| match a.diagnostics() {
            Some(d) => format!("{i} up {} down {} kbps", d.up_kbps, d.down_kbps),
            None => format!("{i} no stats"),
        }).collect();
        eprintln!("agents: {} (last second)", diag.join(", "));
        stop.store(true, Ordering::Relaxed);
        return;
    }
    let end = Instant::now() + Duration::from_secs(secs);
    let mut codes: Vec<Option<i32>> = vec![None; agents.len()];
    while Instant::now() < end && codes.iter().any(|c| c.is_none()) {
        for (i, (_, c)) in children.iter_mut().enumerate() {
            if codes[i].is_none() {
                if let Ok(Some(st)) = c.try_wait() {
                    codes[i] = Some(st.code().unwrap_or(-1));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    for (i, (id, c)) in children.iter_mut().enumerate() {
        if codes[i].is_none() {
            let _ = c.kill();
            let _ = c.wait();
            eprintln!("player {id}: still running after {secs} s, stopped");
        } else {
            eprintln!("player {id}: exit {:?}", codes[i]);
        }
    }
    for (agent, id) in agents.iter().zip(ids.iter()) {
        if let Some(d) = agent.diagnostics() {
            eprintln!("agent {id}: up {} down {} kbps (last second)", d.up_kbps, d.down_kbps);
        }
    }
    stop.store(true, Ordering::Relaxed);
    std::process::exit(if codes.iter().all(|c| matches!(c, Some(0) | None)) { 0 } else { 1 });
}
