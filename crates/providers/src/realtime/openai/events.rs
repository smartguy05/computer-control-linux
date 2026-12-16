//! JSON messages for the OpenAI Realtime API.
//! Accepts both GA (`response.output_audio.delta`) and beta (`response.audio.delta`) names.

use super::RATE;
use crate::realtime::pcm_from_b64;
use cc_core::traits::RealtimeEvent;
use cc_core::traits::realtime::RealtimeConfig;
use serde_json::{Value, json};

/// The first message: instructions, audio formats, VAD, transcription and tools.
pub fn session_update(model: &str, voice: &str, config: &RealtimeConfig) -> Value {
    let tools: Vec<Value> = config
        .tools
        .iter()
        .map(|t| json!({"type":"function","name":t["name"],"description":t["description"],"parameters":t["parameters"]}))
        .collect();
    json!({
        "type": "session.update",
        "session": {
            "type": "realtime",
            "model": model,
            "instructions": config.instructions,
            "output_modalities": ["audio"],
            "audio": {
                "input": {
                    "format": {"type": "audio/pcm", "rate": RATE},
                    "turn_detection": {"type": "server_vad"},
                    "transcription": {"model": "gpt-4o-mini-transcribe"}
                },
                "output": {"format": {"type": "audio/pcm", "rate": RATE}, "voice": voice}
            },
            "tools": tools,
            "tool_choice": "auto"
        }
    })
}

/// Session for read-aloud only: no microphone, no VAD, no tools.
pub fn tts_session_update(model: &str, voice: &str, instructions: &str) -> Value {
    json!({
        "type": "session.update",
        "session": {
            "type": "realtime",
            "model": model,
            "instructions": instructions,
            "output_modalities": ["audio"],
            "audio": {
                "input": {"format": {"type": "audio/pcm", "rate": RATE}, "turn_detection": null},
                "output": {"format": {"type": "audio/pcm", "rate": RATE}, "voice": voice}
            }
        }
    })
}

/// An out-of-band response that reads `text` aloud. `conversation: none` keeps it out
/// of the session history, so one socket can be reused without growing the context.
pub fn tts_request(text: &str) -> Value {
    json!({
        "type": "response.create",
        "response": {
            "conversation": "none",
            "output_modalities": ["audio"],
            "input": [{"type":"message","role":"user","content":[{"type":"input_text","text":text}]}]
        }
    })
}

/// Map one server event to zero or more [`RealtimeEvent`]s.
pub fn map_event(v: &Value) -> Vec<RealtimeEvent> {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    match v["type"].as_str().unwrap_or_default() {
        "response.output_audio.delta" | "response.audio.delta" => {
            vec![RealtimeEvent::Audio(pcm_from_b64(&s("delta")))]
        }
        "response.output_audio_transcript.delta" | "response.audio_transcript.delta" => {
            vec![RealtimeEvent::AssistantTranscript(s("delta"))]
        }
        "conversation.item.input_audio_transcription.completed" => {
            vec![RealtimeEvent::UserTranscript(s("transcript"))]
        }
        "input_audio_buffer.speech_started" => vec![RealtimeEvent::SpeechStarted],
        "response.function_call_arguments.done" => vec![RealtimeEvent::ToolCall {
            call_id: s("call_id"),
            name: s("name"),
            arguments: s("arguments"),
        }],
        "response.done" => vec![RealtimeEvent::TurnComplete],
        "error" => vec![RealtimeEvent::Error(
            v["error"]["message"]
                .as_str()
                .unwrap_or("unknown error")
                .to_string(),
        )],
        _ => vec![],
    }
}

/// A user text message followed by a response request.
pub fn user_text(text: &str) -> [Value; 2] {
    [
        json!({"type":"conversation.item.create","item":{"type":"message","role":"user","content":[{"type":"input_text","text":text}]}}),
        json!({"type":"response.create"}),
    ]
}

/// A screenshot as a user message (no response requested; the next speech turn sees it).
pub fn user_image(jpeg_b64: &str) -> Value {
    json!({"type":"conversation.item.create","item":{"type":"message","role":"user","content":[
        {"type":"input_image","image_url":format!("data:image/jpeg;base64,{jpeg_b64}")}]}})
}

/// A tool result followed by a response request.
pub fn tool_output(call_id: &str, output: &str) -> [Value; 2] {
    [
        json!({"type":"conversation.item.create","item":{"type":"function_call_output","call_id":call_id,"output":output}}),
        json!({"type":"response.create"}),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realtime::pcm_to_b64;

    #[test]
    fn maps_ga_and_beta_events() {
        let b64 = pcm_to_b64(&[1, 2]);
        assert_eq!(
            map_event(&json!({"type":"response.output_audio.delta","delta":b64})),
            vec![RealtimeEvent::Audio(vec![1, 2])]
        );
        assert_eq!(
            map_event(&json!({"type":"response.audio.delta","delta":b64})),
            vec![RealtimeEvent::Audio(vec![1, 2])]
        );
        let call = json!({"type":"response.function_call_arguments.done","call_id":"c1","name":"click","arguments":"{}"});
        assert!(
            matches!(&map_event(&call)[0], RealtimeEvent::ToolCall { call_id, .. } if call_id == "c1")
        );
        assert_eq!(
            map_event(&json!({"type":"error","error":{"message":"boom"}})),
            vec![RealtimeEvent::Error("boom".into())]
        );
        assert!(map_event(&json!({"type":"session.created"})).is_empty());
    }

    #[test]
    fn tts_messages_shape() {
        let v = tts_session_update("m", "marin", "read it");
        assert_eq!(v["session"]["audio"]["output"]["voice"], "marin");
        assert!(v["session"]["audio"]["input"]["turn_detection"].is_null());
        assert!(v["session"].get("tools").is_none());
        let r = tts_request("Hello there");
        assert_eq!(r["response"]["conversation"], "none");
        assert_eq!(
            r["response"]["input"][0]["content"][0]["text"],
            "Hello there"
        );
    }

    #[test]
    fn session_update_shape() {
        let cfg = RealtimeConfig {
            instructions: "be brief".into(),
            voice: None,
            tools: vec![json!({"name":"click","description":"d","parameters":{"type":"object"}})],
        };
        let v = session_update("gpt-realtime", "marin", &cfg);
        assert_eq!(v["session"]["type"], "realtime");
        assert_eq!(v["session"]["audio"]["input"]["format"]["rate"], 24000);
        assert_eq!(v["session"]["tools"][0]["type"], "function");
    }
}
