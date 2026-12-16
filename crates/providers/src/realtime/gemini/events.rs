//! JSON messages for the Gemini Live API.

use super::INPUT_RATE;
use crate::realtime::pcm_from_b64;
use cc_core::traits::RealtimeEvent;
use cc_core::traits::realtime::RealtimeConfig;
use serde_json::{Value, json};

/// The mandatory first message.
pub fn setup_message(model: &str, voice: &str, config: &RealtimeConfig) -> Value {
    let model = if model.starts_with("models/") {
        model.to_string()
    } else {
        format!("models/{model}")
    };
    let mut setup = json!({
        "model": model,
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": voice}}}
        },
        "systemInstruction": {"parts": [{"text": config.instructions}]},
        "inputAudioTranscription": {},
        "outputAudioTranscription": {}
    });
    if !config.tools.is_empty() {
        setup["tools"] = json!([{"functionDeclarations": config.tools}]);
    }
    json!({"setup": setup})
}

/// Map one server message to zero or more events.
pub fn map_event(v: &Value) -> Vec<RealtimeEvent> {
    let mut out = Vec::new();
    if let Some(calls) = v["toolCall"]["functionCalls"].as_array() {
        for c in calls {
            out.push(RealtimeEvent::ToolCall {
                call_id: c["id"].as_str().unwrap_or_default().to_string(),
                name: c["name"].as_str().unwrap_or_default().to_string(),
                arguments: c["args"].to_string(),
            });
        }
    }
    let content = &v["serverContent"];
    if content.is_object() {
        if content["interrupted"] == true {
            out.push(RealtimeEvent::SpeechStarted);
        }
        if let Some(t) = content["inputTranscription"]["text"].as_str() {
            out.push(RealtimeEvent::UserTranscript(t.to_string()));
        }
        if let Some(t) = content["outputTranscription"]["text"].as_str() {
            out.push(RealtimeEvent::AssistantTranscript(t.to_string()));
        }
        for part in content["modelTurn"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(data) = part["inlineData"]["data"].as_str() {
                out.push(RealtimeEvent::Audio(pcm_from_b64(data)));
            }
        }
        if content["turnComplete"] == true {
            out.push(RealtimeEvent::TurnComplete);
        }
    }
    if let Some(msg) = v["error"]["message"].as_str() {
        out.push(RealtimeEvent::Error(msg.to_string()));
    }
    out
}

pub fn audio_input(pcm_b64: &str) -> Value {
    json!({"realtimeInput": {"audio": {"data": pcm_b64, "mimeType": format!("audio/pcm;rate={INPUT_RATE}")}}})
}

pub fn image_input(jpeg_b64: &str) -> Value {
    json!({"realtimeInput": {"video": {"data": jpeg_b64, "mimeType": "image/jpeg"}}})
}

pub fn text_input(text: &str) -> Value {
    json!({"clientContent": {"turns": [{"role": "user", "parts": [{"text": text}]}], "turnComplete": true}})
}

pub fn tool_response(id: &str, name: &str, output: &str) -> Value {
    json!({"toolResponse": {"functionResponses": [{"id": id, "name": name, "response": {"result": output}}]}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realtime::pcm_to_b64;

    #[test]
    fn maps_server_content_and_tool_calls() {
        let msg = json!({"serverContent":{
            "modelTurn":{"parts":[{"inlineData":{"mimeType":"audio/pcm;rate=24000","data":pcm_to_b64(&[5])}}]},
            "outputTranscription":{"text":"hi"},"turnComplete":true}});
        assert_eq!(
            map_event(&msg),
            vec![
                RealtimeEvent::AssistantTranscript("hi".into()),
                RealtimeEvent::Audio(vec![5]),
                RealtimeEvent::TurnComplete,
            ]
        );
        let call =
            json!({"toolCall":{"functionCalls":[{"id":"f1","name":"click","args":{"x":0.5}}]}});
        assert_eq!(
            map_event(&call),
            vec![RealtimeEvent::ToolCall {
                call_id: "f1".into(),
                name: "click".into(),
                arguments: "{\"x\":0.5}".into()
            }]
        );
        assert!(map_event(&json!({"setupComplete":{}})).is_empty());
    }

    #[test]
    fn setup_shape() {
        let cfg = RealtimeConfig {
            instructions: "i".into(),
            voice: None,
            tools: vec![json!({"name":"click"})],
        };
        let v = setup_message("gem", "Kore", &cfg);
        assert_eq!(v["setup"]["model"], "models/gem");
        assert_eq!(
            v["setup"]["tools"][0]["functionDeclarations"][0]["name"],
            "click"
        );
    }
}
