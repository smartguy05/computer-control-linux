//! The reply voice over a fake Realtime server: streaming, socket reuse, the
//! rate in a fresh session, an abandoned reply, a failed connect.

use super::*;
use crate::realtime::pcm_to_b64;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

/// A fake Realtime server: answers every `response.create` with two audio
/// deltas and `response.done`. Returns its URL and the messages it received.
async fn fake_server() -> (String, mpsc::UnboundedReceiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (seen_tx, seen_rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let seen = seen_tx.clone();
            tokio::spawn(async move {
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                while let Some(Ok(Message::Text(t))) = ws.next().await {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    let is_request = v["type"] == "response.create";
                    let _ = seen.send(v);
                    if is_request {
                        for pcm in [[1i16, 2], [3, 4]] {
                            let delta = json!({"type":"response.output_audio.delta","delta":pcm_to_b64(&pcm)});
                            ws.send(Message::Text(delta.to_string().into()))
                                .await
                                .unwrap();
                        }
                        let done = json!({"type":"response.done"}).to_string();
                        ws.send(Message::Text(done.into())).await.unwrap();
                    }
                }
            });
        }
    });
    (url, seen_rx)
}

#[tokio::test]
async fn streams_audio_and_reuses_the_socket() {
    let (url, mut seen) = fake_server().await;
    let tts = RealtimeTts::new("k".into(), None, None, "warm").with_url(&url);

    let clip = tts.synthesize("Hello").await.unwrap();
    assert_eq!(clip.samples, vec![1, 2, 3, 4]);
    assert_eq!(clip.sample_rate, 24_000);

    let (tx, mut rx) = mpsc::unbounded_channel();
    tts.stream("Again", tx).await.unwrap();
    assert_eq!(rx.recv().await.unwrap().samples, vec![1, 2]);

    let first = seen.recv().await.unwrap();
    assert_eq!(first["type"], "session.update");
    assert!(
        first["session"]["instructions"]
            .as_str()
            .unwrap()
            .contains("warm")
    );
    assert_eq!(
        seen.recv().await.unwrap()["response"]["input"][0]["content"][0]["text"],
        "Hello"
    );
    // Same socket: the next message is the second request, not a new session.
    assert_eq!(seen.recv().await.unwrap()["type"], "response.create");
}

#[tokio::test]
async fn a_new_rate_reaches_the_next_reply() {
    let (url, mut seen) = fake_server().await;
    let rate = SpeechRate::new(1.0);
    let tts = RealtimeTts::new("k".into(), None, None, "calm")
        .with_rate(rate.clone())
        .with_url(&url);
    let normal = tts.instructions();
    assert!(!normal.contains("slowly"), "{normal}");
    tts.synthesize("Hello").await.unwrap();
    rate.set(0.7);
    tts.synthesize("Again").await.unwrap();
    let mut instructions = Vec::new();
    while let Ok(Some(v)) = tokio::time::timeout(Duration::from_millis(200), seen.recv()).await {
        if v["type"] == "session.update" {
            instructions.push(v["session"]["instructions"].as_str().unwrap().to_string());
        }
    }
    assert_eq!(instructions.len(), 2, "a fresh session for the new rate");
    assert_eq!(instructions[0], normal);
    assert!(
        instructions[1].contains("calm. Speak more slowly"),
        "{}",
        instructions[1]
    );
}

/// A server whose first reply stalls after one audio delta.
async fn stalling_server() -> (String, mpsc::UnboundedReceiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (seen_tx, seen_rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut first = true;
        while let Ok((tcp, _)) = listener.accept().await {
            let (seen, stall) = (seen_tx.clone(), std::mem::replace(&mut first, false));
            tokio::spawn(async move {
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                while let Some(Ok(Message::Text(t))) = ws.next().await {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    let is_request = v["type"] == "response.create";
                    let _ = seen.send(v);
                    if is_request {
                        let delta =
                            json!({"type":"response.output_audio.delta","delta":pcm_to_b64(&[9])});
                        let _ = ws.send(Message::Text(delta.to_string().into())).await;
                        if !stall {
                            let done = json!({"type":"response.done"}).to_string();
                            let _ = ws.send(Message::Text(done.into())).await;
                        }
                    }
                }
            });
        }
    });
    (url, seen_rx)
}

#[tokio::test]
async fn an_abandoned_reply_does_not_leak_into_the_next() {
    let (url, mut seen) = stalling_server().await;
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
    let (tx, mut rx) = mpsc::unbounded_channel();
    // Stop listening after the first chunk, as a Stop press does.
    tokio::select! {
        _ = tts.stream("long reply", tx) => panic!("the stalled reply cannot finish"),
        first = rx.recv() => assert_eq!(first.unwrap().samples, vec![9]),
    }
    let clip = tts.synthesize("next").await.unwrap();
    assert_eq!(clip.samples, vec![9]);
    // A fresh socket was opened: a second session.update was sent.
    let types: Vec<String> = std::iter::from_fn(|| seen.try_recv().ok())
        .map(|v| v["type"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(
        types.iter().filter(|t| *t == "session.update").count(),
        2,
        "{types:?}"
    );
}

#[tokio::test]
async fn connection_failure_is_an_error() {
    let tts = RealtimeTts::new("k".into(), None, None, "").with_url("ws://127.0.0.1:1");
    assert!(tts.synthesize("Hi").await.is_err());
}
