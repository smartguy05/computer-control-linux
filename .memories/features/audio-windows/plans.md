# audio-windows: Plans

> Ideas not yet committed to.

- Cache the OneCore `SpeechSynthesizer` (cold `new` was 280 ms in the desktop session in the spike) if the
  fallback voice is used often.
- Report the WASAPI endpoint's effects (`IAudioEffectsManager::GetAudioEffects`) in `doctor`.
