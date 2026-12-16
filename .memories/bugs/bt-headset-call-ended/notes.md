# bt-headset-call-ended: Notes
- Symptom: after each spoken command, the Bluetooth headset (Bose) announces "call ended".
- Root cause: `voice.rs` opened the mic per utterance and dropped it. With WirePlumber autoswitch, capture switches the headset to HFP and back, and the headset announces it.
