//! Only one Rust Puppy at a time (Java 2.34.3, `SingleInstance`). The running pup listens on a local port (this
//! computer only); opening the pup again asks it to come to the front (out of the tray or the taskbar) and then
//! closes, instead of starting a second copy. A copy started by Windows at sign-in (--startup) just closes quietly if
//! one is already running. Its own port and word, not the Java pup's: the two pups can run side by side.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use eframe::egui;

/// A fixed port on 127.0.0.1 that only Rust Puppy uses (the Java pup's is 47391).
const PORT: u16 = 47392;
const HELLO: &str = "rust-puppy";

/// Another copy asked this one to show itself.
static SHOW: AtomicBool = AtomicBool::new(false);
/// The window, once it exists, so a request can wake it.
static CTX: OnceLock<egui::Context> = OnceLock::new();

/// True if this copy should go on starting; false if another Rust Puppy is running (asked to come to the front,
/// unless `quiet`), so this copy should close.
pub fn claim(quiet: bool) -> bool {
    for _ in 0..10 {
        if listen() {
            return true;
        }
        if knock(if quiet { "hello" } else { "show" }).as_deref() == Some(HELLO) {
            return false; // the other pup is there and heard us
        }
        // something else has the port, or the other pup is closing (a restart or an update): wait a moment
        std::thread::sleep(Duration::from_millis(500));
    }
    true // couldn't tell: start anyway rather than not at all
}

fn listen() -> bool {
    let Ok(server) = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)) else {
        return false;
    };
    std::thread::Builder::new()
        .name("single instance".into())
        .spawn(move || {
            for c in server.incoming().flatten() {
                serve(c);
            }
        })
        .is_ok()
}

fn serve(mut c: TcpStream) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
    let mut line = String::new();
    if let Ok(r) = c.try_clone() {
        let _ = BufReader::new(r).read_line(&mut line);
    }
    let _ = c.write_all(format!("{HELLO}\n").as_bytes());
    if line.trim() == "show" {
        SHOW.store(true, Ordering::SeqCst);
        if let Some(ctx) = CTX.get() {
            ctx.request_repaint();
        }
    }
}

/// Sends a word to the running pup; its answer, or none if nobody answered.
fn knock(word: &str) -> Option<String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(1500)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.write_all(format!("{word}\n").as_bytes()).ok()?;
    let mut answer = String::new();
    BufReader::new(s).read_line(&mut answer).ok()?;
    Some(answer.trim().to_string())
}

/// The window exists: requests can wake it.
pub fn ready(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// Whether another copy asked to see the window since last time.
pub fn asked() -> bool {
    SHOW.swap(false, Ordering::SeqCst)
}
