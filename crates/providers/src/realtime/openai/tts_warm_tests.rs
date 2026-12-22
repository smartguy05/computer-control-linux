//! The reply voice's socket: warmed ahead of a reply (when he starts talking)
//! with nothing to read sent, its connect timed apart from the first audio. A
//! socket left open (warmed or idle) that says nothing costs about
//! `FIRST_AUDIO_TIMEOUT`, then the reply is asked again on a fresh one, so a
//! live but slow reply is still spoken by this voice; a fresh socket gets
//! `FRESH_FIRST_AUDIO_TIMEOUT`, then the next voice takes over, not after the
//! 15 s stall. Local fake servers only.

use super::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::time::Instant;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

/// How a fake server answers `response.create`.
#[derive(Clone, Copy)]
enum Answers {
    /// Two audio deltas and `response.done`.
    Audio,
    /// Nothing at all (a socket gone dead while idle looks like this).
    Nothing,
    /// Nothing on its first socket (dead while idle), audio on later ones.
    DeadFirst,
    /// Audio after this many milliseconds (a slow but live API).
    After(u64),
}

/// A fake Realtime server. Returns its URL and every message it received.
async fn server(answers: Answers) -> (String, mpsc::UnboundedReceiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (seen_tx, seen_rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut socket = 0;
        while let Ok((tcp, _)) = listener.accept().await {
            let seen = seen_tx.clone();
            socket += 1;
            let answers = match answers {
                Answers::DeadFirst if socket == 1 => Answers::Nothing,
                Answers::DeadFirst => Answers::Audio,
                other => other,
            };
            tokio::spawn(async move {
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                while let Some(Ok(Message::Text(t))) = ws.next().await {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    let request = v["type"] == "response.create";
                    let _ = seen.send(v);
                    if let (true, Answers::After(wait)) = (request, answers) {
                        tokio::time::sleep(Duration::from_millis(wait)).await;
                    }
                    if request && matches!(answers, Answers::Audio | Answers::After(_)) {
                        let pcm = crate::realtime::pcm_to_b64(&[1, 2]);
                        let delta = json!({"type":"response.output_audio.delta","delta":pcm});
                        let _ = ws.send(Message::Text(delta.to_string().into())).await;
                        let done = json!({"type":"response.done"}).to_string();
                        let _ = ws.send(Message::Text(done.into())).await;
                    }
                }
            });
        }
    });
    (url, seen_rx)
}

fn types(seen: &mut mpsc::UnboundedReceiver<Value>) -> Vec<String> {
    std::iter::from_fn(|| seen.try_recv().ok())
        .map(|v| v["type"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[tokio::test]
async fn warming_opens_the_socket_and_sends_nothing_to_read() {
    let (url, mut seen) = server(Answers::Audio).await;
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    let took = tts.warm_timed().await.unwrap();
    assert!(took.is_some(), "a fresh connection was timed");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(types(&mut seen), ["session.update"]);
    // Already open: nothing to do.
    assert_eq!(tts.warm_timed().await.unwrap(), None);
    // The reply uses that socket: no second session.
    assert_eq!(tts.synthesize("Hello").await.unwrap().samples, vec![1, 2]);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(types(&mut seen), ["response.create"]);
}

#[tokio::test]
async fn the_trait_warm_is_the_same() {
    let (url, mut seen) = server(Answers::Audio).await;
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    TextToSpeech::warm(&tts).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(types(&mut seen), ["session.update"]);
}

#[tokio::test]
async fn a_server_that_never_finishes_the_handshake_costs_the_connect_timeout() {
    assert!(CONNECT_TIMEOUT <= Duration::from_secs(3));
    // Accepts the TCP connection, then says nothing.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((tcp, _)) = listener.accept().await {
            held.push(tcp);
        }
    });
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    // Bounded here too, so a missing timeout fails the test instead of hanging it.
    let limit = CONNECT_TIMEOUT * 2 + Duration::from_secs(1);
    let said = tokio::time::timeout(limit, tts.synthesize("Hi")).await;
    assert!(matches!(said, Ok(Err(_))), "no error within {limit:?}");
    let limit = CONNECT_TIMEOUT + Duration::from_secs(1);
    let warmed = tokio::time::timeout(limit, tts.warm_timed()).await;
    assert!(matches!(warmed, Ok(Err(_))), "no error within {limit:?}");
}

#[tokio::test]
async fn a_socket_dead_while_idle_costs_about_two_seconds_then_a_fresh_one_speaks() {
    assert!(FIRST_AUDIO_TIMEOUT <= Duration::from_millis(2500));
    let (url, mut seen) = server(Answers::DeadFirst).await;
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    tts.warm_timed().await.unwrap();
    let started = Instant::now();
    let clip = tts.synthesize("Hi").await.unwrap();
    let took = started.elapsed();
    assert_eq!(clip.samples, vec![1, 2], "this voice, on a fresh socket");
    assert!(
        took >= FIRST_AUDIO_TIMEOUT && took < FIRST_AUDIO_TIMEOUT + Duration::from_secs(1),
        "{took:?}"
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    let t = types(&mut seen);
    assert_eq!(
        t.iter().filter(|t| *t == "session.update").count(),
        2,
        "{t:?}"
    );
}

#[tokio::test]
async fn a_slow_but_live_reply_on_a_fresh_socket_is_still_this_voice() {
    // An API slowdown: 2.5 s to the first audio. It must not fail over to a
    // local voice (local CPU, a second voice in one answer).
    assert!(FRESH_FIRST_AUDIO_TIMEOUT >= Duration::from_secs(4));
    let (url, _seen) = server(Answers::After(2500)).await;
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    assert_eq!(tts.synthesize("Hi").await.unwrap().samples, vec![1, 2]);
}

#[tokio::test]
async fn a_server_that_never_speaks_fails_over_in_seconds_not_fifteen() {
    let (url, _seen) = server(Answers::Nothing).await;
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    tts.warm_timed().await.unwrap();
    let started = Instant::now();
    let limit = FIRST_AUDIO_TIMEOUT + FRESH_FIRST_AUDIO_TIMEOUT + Duration::from_secs(1);
    assert!(limit < STALL, "{limit:?}");
    let said = tokio::time::timeout(limit, tts.synthesize("Hi")).await;
    assert!(
        matches!(said, Ok(Err(_))),
        "no error within {limit:?} ({:?})",
        started.elapsed()
    );
}
