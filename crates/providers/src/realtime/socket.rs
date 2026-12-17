//! WebSocket plumbing shared by the live providers.

use base64::Engine;
use cc_core::traits::RealtimeEvent;
use cc_core::{CoreError, Result};
use futures_util::SinkExt;
use futures_util::stream::{SplitSink, StreamExt};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Sink = SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>;

/// Encode PCM16 samples as base64 little-endian bytes.
pub fn pcm_to_b64(pcm: &[i16]) -> String {
    let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Decode base64 little-endian PCM16.
pub fn pcm_from_b64(data: &str) -> Vec<i16> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .unwrap_or_default();
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c))
        .collect()
}

/// An open socket: a JSON sender plus a background reader that maps frames to events.
pub struct WsSession {
    sink: Sink,
    events: Option<mpsc::Receiver<RealtimeEvent>>,
}

impl WsSession {
    /// Connect with extra headers; `map` turns each JSON frame into zero or more events.
    pub async fn connect(
        url: &str,
        headers: &[(&str, String)],
        map: fn(&Value) -> Vec<RealtimeEvent>,
    ) -> Result<Self> {
        let mut request = url
            .to_string()
            .into_client_request()
            .map_err(|e| CoreError::Model(e.to_string()))?;
        for (k, v) in headers {
            let value = HeaderValue::from_str(v).map_err(|e| CoreError::Model(e.to_string()))?;
            let name = HeaderName::from_bytes(k.as_bytes())
                .map_err(|e| CoreError::Model(e.to_string()))?;
            request.headers_mut().insert(name, value);
        }
        let (ws, _) = connect_async(request)
            .await
            .map_err(|e| CoreError::Model(format!("live connection failed: {e}")))?;
        let (sink, mut stream) = ws.split();
        let (tx, rx) = mpsc::channel(256);
        tokio::spawn(async move {
            while let Some(frame) = stream.next().await {
                let text = match frame {
                    Ok(Message::Text(t)) => t.to_string(),
                    // Gemini sends JSON in binary frames.
                    Ok(Message::Binary(b)) => String::from_utf8_lossy(&b).into_owned(),
                    Ok(Message::Close(_)) | Err(_) => break,
                    Ok(_) => continue,
                };
                let Ok(value) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                for event in map(&value) {
                    if tx.send(event).await.is_err() {
                        return;
                    }
                }
            }
            let _ = tx.send(RealtimeEvent::Closed).await;
        });
        Ok(Self {
            sink,
            events: Some(rx),
        })
    }

    /// Send one JSON message.
    pub async fn send(&mut self, value: &Value) -> Result<()> {
        self.sink
            .send(Message::Text(value.to_string().into()))
            .await
            .map_err(|e| CoreError::Model(format!("live send failed: {e}")))
    }

    /// Take the event receiver (once).
    pub fn take_events(&mut self) -> mpsc::Receiver<RealtimeEvent> {
        self.events.take().unwrap_or_else(|| mpsc::channel(1).1)
    }

    pub async fn close(&mut self) -> Result<()> {
        let _ = self.sink.send(Message::Close(None)).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_roundtrip() {
        let pcm = vec![0i16, 1, -1, i16::MAX, i16::MIN];
        assert_eq!(pcm_from_b64(&pcm_to_b64(&pcm)), pcm);
    }
}
