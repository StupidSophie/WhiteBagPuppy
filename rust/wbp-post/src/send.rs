//! Sending posts (the pup's `DiscordWebhook.post` and `Outbox`): one at a time, one retry when the other end couldn't
//! be reached or had a hiccup, Discord's "slow down" honoured, and posts for a Biscuit that's restarting kept in the
//! outbox folder and sent when it's back (oldest first, kept two days, between restarts).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::links::moved_biscuit;
use crate::message::{hint, multipart, post_target, Target};

/// Where the diary lines go.
pub type Log = Arc<dyn Fn(String) + Send + Sync>;

/// The answer to a POST: its HTTP code, its Retry-After header, and the start of its body; or why it didn't get one.
pub type Answer = Result<(u16, Option<String>, String), String>;

/// Sends one POST (replaceable for tests).
pub type Transport = Arc<dyn Fn(&str, &str, &[u8]) -> Answer + Send + Sync>;

/// The real thing: 10 s to connect, 30 s to answer.
pub fn http(user_agent: &str) -> Transport {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(30))
        .user_agent(user_agent)
        .build();
    Arc::new(move |url: &str, content_type: &str, body: &[u8]| {
        let res = agent
            .post(url.trim())
            .set("Content-Type", content_type)
            .send_bytes(body);
        let resp = match res {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(e) => return Err(e.to_string()),
        };
        let code = resp.status();
        // a refused /pup link (401/403) locks the pup until a new one is pasted (Java 2.34.80)
        crate::health::answered(url, code as i32);
        let retry = resp.header("Retry-After").map(String::from);
        let mut text = Vec::new();
        let _ = resp.into_reader().take(4096).read_to_end(&mut text);
        Ok((code, retry, String::from_utf8_lossy(&text).into_owned()))
    })
}

/// How long Discord asks to wait (Retry-After, in seconds), as the Java reads it.
fn retry_after_ms(header: Option<&str>) -> u64 {
    match header.and_then(|h| h.trim().parse::<f64>().ok()) {
        Some(s) => ((s * 1000.0) as i64 + 250).max(500) as u64,
        None => 2000,
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Posts for Biscuit that couldn't go through, kept as files: `<time>-<n>.body` and `.meta` (link, content type,
/// what it is).
pub struct Outbox {
    pub dir: PathBuf,
    /// How long between tries.
    pub retry: Duration,
    /// How long a post is kept before giving up.
    pub keep: Duration,
    worker: Mutex<bool>,
}

impl Outbox {
    pub fn new(dir: &Path) -> Outbox {
        Outbox {
            dir: dir.to_path_buf(),
            retry: Duration::from_secs(60),
            keep: Duration::from_secs(48 * 3600),
            worker: Mutex::new(false),
        }
    }

    /// Keeps a post to send later.
    pub fn hold(
        &self,
        url: &str,
        content_type: &str,
        body: &[u8],
        what: &str,
    ) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!(
            "{}-{:06x}",
            now_ms(),
            (n ^ std::process::id() as u64) & 0xffffff
        );
        std::fs::write(self.dir.join(format!("{name}.body")), body)?;
        std::fs::write(
            self.dir.join(format!("{name}.meta")),
            format!("{url}\n{content_type}\n{}\n", what.replace('\n', " ")),
        )
    }

    /// Posts waiting.
    pub fn waiting(&self) -> usize {
        self.metas().len()
    }

    fn metas(&self) -> Vec<PathBuf> {
        let mut m: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "meta"))
                    .collect()
            })
            .unwrap_or_default();
        m.sort();
        m
    }

    /// Tries everything waiting, oldest first; false if Biscuit still isn't answering.
    pub fn send_all(&self, send: &Transport, log: &Log) -> bool {
        for meta in self.metas() {
            let body_file = meta.with_extension("body");
            let gone = || {
                let _ = std::fs::remove_file(&meta);
                let _ = std::fs::remove_file(&body_file);
            };
            let (Ok(m), Ok(body)) = (std::fs::read_to_string(&meta), std::fs::read(&body_file))
            else {
                gone(); // unreadable: don't get stuck on it
                continue;
            };
            let lines: Vec<&str> = m.split('\n').collect();
            let stem = meta
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let Ok(made) = stem.split('-').next().unwrap_or("").parse::<i64>() else {
                gone();
                continue;
            };
            let what = lines
                .get(2)
                .copied()
                .filter(|w| !w.is_empty())
                .unwrap_or("post");
            if now_ms() - made > self.keep.as_millis() as i64 {
                log(format!(
                    "*sad ears* gave up on the {what} from two days ago: Biscuit never answered."
                ));
                gone();
                continue;
            }
            // held while Biscuit was at its old address: it moved (same code), so it goes to the new one
            let url = moved_biscuit(lines.first().copied().unwrap_or(""));
            match send(&url, lines.get(1).copied().unwrap_or(""), &body) {
                Ok((200..=299, _, _)) => {
                    log(format!("*finally drops it at Biscuit's feet* sent the {what} I was holding! *proud tail wag*"));
                    gone();
                }
                Ok((c, _, _)) if c >= 500 || c == 429 => return false, // still down (or busy): later, in order
                Err(_) => return false,
                Ok((c, _, _)) => {
                    log(format!("*whimper* Biscuit wouldn't take the {what} I was holding (HTTP {c}), so I let it go."));
                    gone();
                }
            }
        }
        true
    }

    /// Starts sending what's waiting in the background (also at start-up, for posts kept last time).
    pub fn start(self: &Arc<Self>, send: Transport, log: Log) {
        let mut running = self.worker.lock().unwrap();
        if *running || self.waiting() == 0 {
            return;
        }
        *running = true;
        let me = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(me.retry);
            if !me.send_all(&send, &log) {
                continue;
            }
            let mut running = me.worker.lock().unwrap();
            if me.waiting() == 0 {
                *running = false;
                return;
            }
        });
    }
}

/// A post to make on the posting thread.
pub type Job = Box<dyn FnOnce(&Poster) + Send>;

/// Sends posts the pup's way.
pub struct Poster {
    pub send: Transport,
    pub log: Log,
    pub outbox: Arc<Outbox>,
    /// The wait before the one retry.
    pub retry_pause: Duration,
}

/// Tries per post: one retry, and only when the other end couldn't be reached or had a hiccup.
const TRIES: u32 = 2;

impl Poster {
    pub fn new(send: Transport, log: Log, outbox_dir: &Path) -> Poster {
        let outbox = Arc::new(Outbox::new(outbox_dir));
        outbox.start(send.clone(), log.clone()); // posts kept from last time Biscuit was down
        Poster {
            send,
            log,
            outbox,
            retry_pause: Duration::from_secs(5),
        }
    }

    /// Biscuit is restarting (or deploying): keep the post and send it when it's back. Not for test posts.
    fn hold_for_biscuit(
        &self,
        biscuit: bool,
        url: &str,
        content_type: &str,
        body: &[u8],
        what: &str,
    ) -> bool {
        if !biscuit || what.starts_with("test") {
            return false;
        }
        if let Err(e) = self.outbox.hold(url, content_type, body, what) {
            (self.log)(format!("*whimper* couldn't keep the {what} for later: {e}"));
            return true;
        }
        (self.log)(format!(
            "*holds it gently in mouth* Biscuit isn't answering right now (probably restarting), so I'm keeping the {what} and will send it as soon as Biscuit is back."
        ));
        self.outbox.start(self.send.clone(), self.log.clone());
        true
    }

    /// Sends a post (JSON, and pictures if any), waiting for the answer. `what` names it in the diary ("White bag").
    pub fn post(&self, url: &str, json: &str, files: &[(String, Vec<u8>)], what: &str) {
        let boundary = format!(
            "----WhiteBag{:x}",
            now_ms() as u64 ^ (std::process::id() as u64) << 20
        );
        let (body, content_type) = if files.is_empty() {
            (
                json.as_bytes().to_vec(),
                "application/json; charset=utf-8".to_string(),
            )
        } else {
            (
                multipart(&boundary, json, files),
                format!("multipart/form-data; boundary={boundary}"),
            )
        };
        let (url, target) = post_target(url);
        let (discord, biscuit) = (target == Target::Discord, target == Target::Biscuit);
        let who = match target {
            Target::Discord => "Discord".to_string(),
            Target::Biscuit => "Biscuit".to_string(),
            Target::Other => format!("the bot ({})", host(&url)),
        };
        let feet = match target {
            Target::Discord => "Discord's",
            Target::Biscuit => "Biscuit's",
            Target::Other => "the bot's",
        };
        for attempt in 1..=TRIES {
            match (self.send)(&url, &content_type, &body) {
                Ok((code @ 200..=299, _, _)) => {
                    let _ = code;
                    (self.log)(format!(
                        "*drops it at {feet} feet* sent the {what}! *proud tail wag*"
                    ));
                    return;
                }
                Ok((code, retry, response)) => {
                    if code == 429 && attempt < TRIES {
                        let wait = retry_after_ms(retry.as_deref()).min(30_000);
                        (self.log)(format!(
                            "*waits patiently* {who} says slow down, trying once more in {}s.",
                            wait / 1000
                        ));
                        std::thread::sleep(Duration::from_millis(wait));
                        continue;
                    }
                    if code >= 500
                        && attempt == TRIES
                        && self.hold_for_biscuit(biscuit, &url, &content_type, &body, what)
                    {
                        return;
                    }
                    // Biscuit restarting: quietly try again, then keep it
                    if !(biscuit && code >= 500) {
                        let resp = if response.is_empty() {
                            String::new()
                        } else {
                            format!(" ({response})")
                        };
                        let h = if biscuit {
                            String::new()
                        } else {
                            hint(discord, code as i32, body.len() as u64)
                        };
                        (self.log)(format!("*whimper* couldn't send the {what}: {who} answered HTTP {code}{resp}. {h}"));
                    }
                    if code < 500 || attempt == TRIES {
                        return;
                    }
                }
                Err(e) => {
                    if attempt == TRIES {
                        if self.hold_for_biscuit(biscuit, &url, &content_type, &body, what) {
                            return;
                        }
                        let h = if biscuit {
                            "Biscuit may be restarting: it'll work again in a minute.".to_string()
                        } else {
                            hint(discord, -1, body.len() as u64)
                        };
                        (self.log)(format!(
                            "*whimper* couldn't send the {what} to {who}: {e}. {h}"
                        ));
                        return;
                    }
                }
            }
            std::thread::sleep(self.retry_pause);
        }
    }

    /// Sends posts one at a time on their own thread, so the caller never waits; each job makes its post there
    /// (drawing its pictures off the caller's thread too). The thread ends once the sender is dropped and every
    /// job is done.
    pub fn spawn(self) -> (mpsc::Sender<Job>, std::thread::JoinHandle<()>) {
        let (tx, rx) = mpsc::channel::<Job>();
        let handle = std::thread::Builder::new()
            .name("posts".into())
            .spawn(move || {
                for job in rx {
                    job(&self);
                }
            })
            .expect("a thread for posts");
        (tx, handle)
    }
}

fn host(url: &str) -> String {
    let rest = url.trim().split_once("://").map(|(_, r)| r).unwrap_or("?");
    let h = rest.split(['/', '?', '#']).next().unwrap_or("?");
    h.rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(h)
        .split(':')
        .next()
        .unwrap_or("?")
        .to_string()
}
