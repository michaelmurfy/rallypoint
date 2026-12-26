//! The real binary on loopback.
use generals_proto::secure::{self, Session};
use generals_proto::{Packet, Wire};
use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Relay { child: Child, dir: std::path::PathBuf, port: u16 }
impl Drop for Relay { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::remove_dir_all(&self.dir); } }

fn relay(name: &str) -> (Relay, BufReader<std::process::ChildStderr>) {
    let dir = std::env::temp_dir().join(format!("rallypoint-test-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("serials.txt"), "AAA\nBBB\n").unwrap();
    let port = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rallypoint-server"))
        .args(["--serials", dir.join("serials.txt").to_str().unwrap(), "--bind", &format!("127.0.0.1:{port}"), "run"])
        .env("HEALTH_FILE", dir.join("alive")).env_remove("ALLOWED_COUNTRIES").stderr(Stdio::piped()).spawn().unwrap();
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut line = String::new();
    while !line.contains("listening on") { line.clear(); assert!(err.read_line(&mut line).unwrap() > 0); }
    (Relay { child, dir, port }, err)
}
fn ask(s: &UdpSocket, w: &Wire) -> Option<Wire> {
    s.send(&w.encode()).unwrap();
    let mut b = [0u8; 2048];
    s.recv(&mut b).ok().and_then(|n| Wire::decode(&b[..n]))
}
fn join(port: u16, serial: &str) -> (UdpSocket, Option<Session>) {
    let s = UdpSocket::bind("127.0.0.1:0").unwrap();
    s.connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let Some(Wire::KeyReply { key }) = ask(&s, &Wire::KeyRequest) else { panic!("no key") };
    let Some(Wire::Challenge { cookie }) = ask(&s, &Wire::Hs1 { cookie: [0; 16], msg: vec![0; 80] }) else { panic!("no cookie") };
    let (msg, p) = secure::client_start(&key, &Packet::Hello { serial: serial.into(), room: "r".into(), verifier: [0; 32] }, &cookie).unwrap();
    let session = match ask(&s, &Wire::Hs1 { cookie, msg }) {
        Some(Wire::Hs2 { msg }) => match p.finish(&msg).unwrap() { (Packet::Welcome { .. }, c) => Some(c), _ => None },
        _ => None,
    };
    (s, session)
}
fn ping(s: &UdpSocket, c: &Session) -> bool {
    s.set_nonblocking(true).unwrap(); // a ping has three answers: drop what is left of the last one
    while s.recv(&mut [0u8; 2048]).is_ok() {}
    s.set_nonblocking(false).unwrap();
    matches!(ask(s, &Wire::Transport { data: c.seal(&Packet::Ping) }), Some(Wire::Transport { .. }))
}

#[test]
fn an_unreadable_serial_file_does_not_disconnect_everyone() {
    let (r, _err) = relay("serials");
    let (s, c) = join(r.port, "AAA");
    let c = c.expect("joined");
    assert!(ping(&s, &c));
    std::thread::sleep(Duration::from_millis(100));
    let f = r.dir.join("serials.txt");
    std::fs::rename(&f, r.dir.join("moved")).unwrap(); // or an editor truncating it, or a read error
    std::thread::sleep(Duration::from_millis(2500));
    std::fs::rename(r.dir.join("moved"), &f).unwrap();
    assert!(ping(&s, &c), "the session was dropped because the file was missing for a moment");
}

#[test]
fn a_closed_log_pipe_does_not_stop_the_relay() {
    let (mut r, err) = relay("stderr");
    drop(err);
    let _ = std::panic::catch_unwind(|| join(r.port, "AAA"));
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        if let Some(st) = r.child.try_wait().unwrap() { panic!("the relay exited: {st}"); }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(unix)]
#[test]
fn the_serial_file_is_not_world_readable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rallypoint-test-mode-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("serials.txt");
    let run = |a: &[&str]| Command::new(env!("CARGO_BIN_EXE_rallypoint-server")).args(["--serials", f.to_str().unwrap()]).args(a).output().unwrap();
    let serial = String::from_utf8(run(&["issue", "x"]).stdout).unwrap();
    let mode = || std::fs::metadata(&f).unwrap().permissions().mode() & 0o777;
    let issued = mode();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
    run(&["revoke", serial.trim()]);
    let revoked = mode();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((issued & 0o077, revoked & 0o077), (0, 0), "after issue {issued:o}, after revoke of a 0600 file {revoked:o}");
}
