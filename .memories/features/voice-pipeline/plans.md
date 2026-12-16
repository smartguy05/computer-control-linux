# voice-pipeline: Plans

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- Replace the energy VAD with Silero VAD (ONNX) if false triggers are common.
- Stream the reply sentence by sentence into piper for lower latency.
