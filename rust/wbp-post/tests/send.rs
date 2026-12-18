//! Sending posts the pup's way: with a scripted stand-in for the network (every path the Java's `post` takes), and
//! once for real against a small HTTP server on this machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wbp_post::send::{http, Answer, Log, Poster, Transport};

/// Requests seen: link, content type, body length.
type Seen = Arc<Mutex<Vec<(String, String, usize)>>>;

/// A stand-in network: answers from a script, and remembers each request.
fn scripted(answers: Vec<Answer>) -> (Transport, Seen) {
    let script = Arc::new(Mutex::new(answers.into_iter()));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = seen.clone();
    let t: Transport = Arc::new(move |url: &str, ct: &str, body: &[u8]| {
        s2.lock()
            .unwrap()
            .push((url.to_string(), ct.to_string(), body.len()));
        script
            .lock()
            .unwrap()
            .next()
            .unwrap_or(Ok((200, None, String::new())))
    });
    (t, seen)
}

fn diary() -> (Log, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let l2 = lines.clone();
    (Arc::new(move |s: String| l2.lock().unwrap().push(s)), lines)
}

fn poster(t: Transport, log: Log, name: &str) -> Poster {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("outbox-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Poster::new(t, log, &dir);
    p.retry_pause = Duration::from_millis(5);
    p
}

const HOOK: &str = "https://discord.com/api/webhooks/1/x";
const BISCUIT: &str = "https://femcore.gay/pup/post?code=ab-1";

#[test]
fn sent_first_time() {
    let (t, seen) = scripted(vec![Ok((204, None, String::new()))]);
    let (log, lines) = diary();
    poster(t, log, "first").post(HOOK, "{}", &[], "White bag");
    assert_eq!(
        seen.lock().unwrap()[0],
        (
            HOOK.to_string(),
            "application/json; charset=utf-8".to_string(),
            2
        )
    );
    assert_eq!(
        *lines.lock().unwrap(),
        ["*drops it at Discord's feet* sent the White bag! *proud tail wag*"]
    );
}

#[test]
fn slow_down_then_sent() {
    let (t, seen) = scripted(vec![
        Ok((429, Some("0.01".into()), String::new())),
        Ok((200, None, String::new())),
    ]);
    let (log, lines) = diary();
    poster(t, log, "slow").post(
        HOOK,
        "{}",
        &[("loot.png".into(), vec![1, 2, 3])],
        "White bag",
    );
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(
        seen[0]
            .1
            .starts_with("multipart/form-data; boundary=----WhiteBag"),
        "pictures go as multipart"
    );
    let lines = lines.lock().unwrap();
    assert_eq!(
        lines[0],
        "*waits patiently* Discord says slow down, trying once more in 0s."
    );
    assert!(lines[1].starts_with("*drops it at Discord's feet*"));
}

#[test]
fn a_deleted_webhook_isnt_tried_again() {
    let (t, seen) = scripted(vec![Ok((
        404,
        None,
        "{\"message\": \"Unknown Webhook\"}".into(),
    ))]);
    let (log, lines) = diary();
    poster(t, log, "gone").post(HOOK, "{}", &[], "White bag");
    assert_eq!(seen.lock().unwrap().len(), 1);
    assert_eq!(
        *lines.lock().unwrap(),
        ["*whimper* couldn't send the White bag: Discord answered HTTP 404 ({\"message\": \"Unknown Webhook\"}). Please check the webhook URL (the webhook may have been deleted)."]
    );
}

#[test]
fn unreachable_is_tried_twice() {
    let (t, seen) = scripted(vec![
        Err("connection refused".into()),
        Err("connection refused".into()),
    ]);
    let (log, lines) = diary();
    poster(t, log, "down").post(HOOK, "{}", &[], "White bag");
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert_eq!(
        *lines.lock().unwrap(),
        ["*whimper* couldn't send the White bag to Discord: connection refused. The post was 0.0 MB; if that's big, Discord may have refused it. Otherwise check your internet."]
    );
}

#[test]
fn biscuit_down_keeps_the_post_then_sends_it() {
    let (t, seen) = scripted(vec![
        Ok((502, None, String::new())),
        Ok((503, None, String::new())),
    ]);
    let (log, lines) = diary();
    let p = poster(t.clone(), log.clone(), "biscuit");
    p.post(BISCUIT, "{\"a\":1}", &[], "White bag");
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(
            seen[0].0, "https://femcore.gay/pup/post?code=ab-1&kind=bags",
            "a Biscuit link says it's a bag"
        );
    }
    assert_eq!(p.outbox.waiting(), 1);
    assert_eq!(
        lines.lock().unwrap().len(),
        1,
        "quiet while Biscuit restarts, then one line"
    );
    assert!(lines.lock().unwrap()[0].starts_with("*holds it gently in mouth*"));
    // Biscuit is back
    assert!(p.outbox.send_all(&t, &log));
    assert_eq!(p.outbox.waiting(), 0);
    assert!(lines.lock().unwrap()[1]
        .starts_with("*finally drops it at Biscuit's feet* sent the White bag"));
    assert_eq!(
        seen.lock().unwrap()[2],
        (
            "https://femcore.gay/pup/post?code=ab-1&kind=bags".to_string(),
            "application/json; charset=utf-8".to_string(),
            7
        )
    );
}

#[test]
fn a_test_post_isnt_kept() {
    let (t, _) = scripted(vec![Err("reset".into()), Err("reset".into())]);
    let (log, lines) = diary();
    let p = poster(t, log, "test");
    p.post(BISCUIT, "{}", &[], "test message");
    assert_eq!(p.outbox.waiting(), 0);
    assert_eq!(
        *lines.lock().unwrap(),
        ["*whimper* couldn't send the test message to Biscuit: reset. Biscuit may be restarting: it'll work again in a minute."]
    );
}

#[test]
fn the_outbox_moves_old_links_and_drops_refused_posts() {
    let (t, seen) = scripted(vec![
        Ok((200, None, String::new())),
        Ok((400, None, String::new())),
    ]);
    let (log, lines) = diary();
    let p = poster(t.clone(), log.clone(), "moved");
    p.outbox
        .hold(
            "https://femcore-production.up.railway.app/pup/post?code=x&kind=bags",
            "application/json",
            b"{}",
            "Red bag",
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(3));
    p.outbox
        .hold(
            "https://femcore.gay/pup/post?code=x&kind=bags",
            "application/json",
            b"{}",
            "Gold bag",
        )
        .unwrap();
    assert!(p.outbox.send_all(&t, &log));
    assert_eq!(
        seen.lock().unwrap()[0].0,
        "https://femcore.gay/pup/post?code=x&kind=bags",
        "Biscuit's new address"
    );
    let lines = lines.lock().unwrap();
    assert!(
        lines[0].contains("sent the Red bag I was holding"),
        "oldest first"
    );
    assert_eq!(
        lines[1],
        "*whimper* Biscuit wouldn't take the Gold bag I was holding (HTTP 400), so I let it go."
    );
    assert_eq!(p.outbox.waiting(), 0);
}

/// A one-request HTTP server: answers `status` and gives back the request (head and body).
fn serve_once(status: &'static str) -> (String, std::thread::JoinHandle<(String, Vec<u8>)>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut head = String::new();
        let mut len = 0usize;
        loop {
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
            if line == "\r\n" {
                break;
            }
            head += &line;
        }
        let mut body = vec![0; len];
        r.read_exact(&mut body).unwrap();
        let mut w = s;
        w.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 5\r\nRetry-After: 2\r\nConnection: close\r\n\r\nhello").as_bytes()).unwrap();
        (head, body)
    });
    (addr, h)
}

#[test]
fn over_real_http() {
    let send = http("WhiteBagPuppy/test");
    let (addr, server) = serve_once("200 OK");
    let got = send(
        &format!("{addr}/pup/post?code=x"),
        "multipart/form-data; boundary=b",
        b"--b\r\nhi\r\n--b--\r\n",
    );
    assert_eq!(got, Ok((200, Some("2".into()), "hello".into())));
    let (head, body) = server.join().unwrap();
    assert!(head.starts_with("POST /pup/post?code=x HTTP/1.1\r\n"));
    let h = head.to_ascii_lowercase();
    assert!(h.contains("content-type: multipart/form-data; boundary=b"));
    assert!(h.contains("user-agent: whitebagpuppy/test"));
    assert_eq!(body, b"--b\r\nhi\r\n--b--\r\n");
    // an error answer is an answer, with its body
    let (addr, server) = serve_once("404 Not Found");
    assert_eq!(
        send(&format!("{addr}/x"), "application/json", b"{}"),
        Ok((404, Some("2".into()), "hello".into()))
    );
    server.join().unwrap();
    // nobody there
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    assert!(send(
        &format!("http://127.0.0.1:{port}/x"),
        "application/json",
        b"{}"
    )
    .is_err());
}

/// The Bag Diary end to end (Java 2.34.38): a queue left last time and a new line go to /pup/diary in one batch,
/// with what's private hidden, and leave the queue file once Biscuit has them.
#[test]
fn bag_diary_sync() {
    use wbp_post::diary::{entry_line, read_queue, Diary, QUEUE_FILE};
    let dir = std::env::temp_dir().join(format!("wbp-diary-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // left by the Java pup (an old row: id and line only)
    std::fs::write(dir.join(QUEUE_FILE), "old-1\taGVsbG8=\n").unwrap();
    let (addr, server) = serve_once("200 OK");
    // no link yet: it waits, and the line is kept in the file
    let d = Diary::start(&dir, None, "WhiteBagPuppy-Diary");
    let line = entry_line(
        "2026-12-19 01:35:00",
        "\u{1F436} White bag! see https://femcore.gay/pup/post?code=secret",
        "/home/sophie",
    );
    assert_eq!(
        line,
        "2026-12-19 01:35:00  White bag! see femcore.gay/(hidden)"
    );
    d.add(line, "Sophie");
    let queued = read_queue(&std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap());
    assert_eq!(queued.len(), 2);
    // now the link
    d.set_link(Some(format!("{addr}/pup/post?code=abc")));
    let (head, body) = server.join().unwrap();
    assert!(
        head.starts_with("POST /pup/diary?code=abc HTTP/1.1\r\n"),
        "{head}"
    );
    let h = head.to_ascii_lowercase();
    assert!(h.contains("content-type: application/json; charset=utf-8"));
    assert!(h.contains("user-agent: whitebagpuppy-diary"));
    let body = String::from_utf8(body).unwrap();
    assert!(
        body.starts_with(r#"{"entries":[{"id":"old-1","player":"","line":"hello"},{"id":""#),
        "{body}"
    );
    assert!(body.ends_with(r#"","player":"Sophie","line":"2026-12-19 01:35:00  White bag! see femcore.gay/(hidden)"}]}"#), "{body}");
    assert!(!body.contains("secret"));
    // Biscuit has them: the queue empties
    for _ in 0..100 {
        if d.waiting() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(d.waiting(), 0);
    assert_eq!(std::fs::read_to_string(dir.join(QUEUE_FILE)).unwrap(), "");
    let _ = std::fs::remove_dir_all(&dir);
}
