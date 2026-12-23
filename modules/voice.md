---
module: voice
status: drafted
consumes: [audio-frame, permission-decision]
produces: [voice-transcription-text, audio-frame, tool-event]
last-updated: 2026-11-03
---

# What it does
Turns microphone audio into text and text into speech **entirely on the
machine**. It exposes `voice.transcribe` (agent-initiated listening) and
`voice.speak` (agent speech), and supports the UI's push-to-talk path without a
tool call. No audio, transcript, or embedding leaves the host.

# In Use
- [whisper.cpp](https://github.com/ggml-org/whisper.cpp) — speech-to-text runtime.
  MIT.
- [whisper-rs](https://crates.io/crates/whisper-rs) — Rust bindings to
  whisper.cpp. 0.16.0, `Unlicense` (permissive; OSI-adjacent but unusual, so it
  is recorded explicitly).
- [Piper](https://github.com/rhasspy/piper) — neural text-to-speech. MIT; voice
  models are licensed per voice and are audited individually.
- [Silero VAD](https://github.com/snakers4/silero-vad) — voice activity
  detection, run through the ONNX runtime. MIT.
- [ort](https://crates.io/crates/ort) — ONNX Runtime bindings for VAD.
  `2.0.0-rc.15`, `MIT OR Apache-2.0`. No 2.0 stable exists yet, so the pin is
  exact (a release candidate that moves between patches).
- [tokio](https://tokio.rs/) — frame intake, VAD, transcription worker.
- [serde](https://serde.rs/) — media frame headers and transcript events.

### License audit
Checked 2026-11-03 against crates.io and the upstream projects.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| whisper.cpp | `MIT` | Allowed | MIT only. | None |
| whisper-rs 0.16.0 | `Unlicense` | Allowed | Public-domain dedication; no attribution duty. Recorded because it is not on the usual list. | Note in the dependency audit |
| Piper | `MIT` | Allowed | MIT only. | None |
| Piper voice model | per voice | Checked before bundling | Most are MIT or CC-BY; a voice with a non-commercial or unclear licence is not shipped. | Record each shipped voice |
| Silero VAD | `MIT` | Allowed | MIT only. | None |
| ort 2.0.0-rc.15 | `MIT OR Apache-2.0` | Allowed | Elect MIT. The ONNX Runtime binary is MIT. A pre-release: re-audit before pinning a later RC or the 2.0 release. | None |

# Excluded
- **Cloud STT or TTS.** The product's audio promise is local; a cloud fallback
  would need a second consent story and a data-processing agreement.
- **A wake word in v1.** Push-to-talk (`Ctrl+Shift+K`) is the only activation.
  Always-listening is a privacy decision, not a latency optimization.
- **Always-on microphone capture.** The device opens on PTT or on an explicit
  `voice.transcribe` call, and closes after the utterance.
- **A bundled voice model with unclear terms.** Voices are data; each one is
  audited and recorded before it ships.
- **Audio on the control socket.** Frames use the media socket with a
  length-prefixed header; control and consent never share it.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| STT | whisper.cpp via `whisper-rs` | `=0.16.0` | Local, CPU-capable, small models that fit the installer budget. |
| TTS | Piper | distro-independent binary | Local neural TTS with permissively licensed voices. |
| VAD | Silero VAD via `ort` | `=2.0.0-rc.15` | Cuts silence before STT; a fixed 20 ms frame is wasteful otherwise. Exact: no stable 2.0 exists. |
| Capture format | 16 kHz mono s16le, 20 ms frames | — | Whisper's native rate; no resampling in the hot path. |
| Transport | Media Unix socket, length-prefixed | — | Drop-oldest backpressure; control is unaffected. |
| Model storage | `~/.local/share/automatron/models/` | — | Same verified-download path as `model-runtime`. |

# File & Folder Layout
```
crates/voice/
  Cargo.toml
  src/lib.rs        ← Voice facade: transcribe(frames), speak(text), status()
  src/capture.rs    ← frame intake, jitter buffer, device loss
  src/vad.rs        ← Silero session; utterance boundaries
  src/stt.rs        ← whisper.cpp context, language, timestamps
  src/tts.rs        ← Piper process, sentence streaming, cancel
  src/media.rs      ← frame header, backpressure, per-session routing
  tests/            ← known-tone round trip, device removal, cancel mid-utterance
```

# Setup Sequence
1. Open the microphone only when PTT is pressed or `voice.transcribe` is called.
2. Buffer 20 ms s16le frames, run VAD, and close the utterance on 500 ms of
   silence or a 30 s cap.
3. Transcribe on a blocking worker; return text with language and timing.
   Cancellation discards the partial result.
4. `voice.speak` streams Piper sentence by sentence so the first word is audible
   before the last is synthesized. A cancel stops playback and synthesis.
5. Emit `tool_event` for both tools and a `voice` status (idle, listening,
   speaking, device missing) for the UI.

# Why this shape
- **Local by construction.** Audio is the most sensitive input the product
  touches. Keeping it on the host removes a whole class of retention and
  subpoena questions.
- **PTT is a prompt, not a tool.** The normal path produces a user prompt; only
  an agent-initiated listen is a tool call, and it prompts like any other
  mutation of the microphone.
- **VAD before STT.** Whisper on silence is slow and invents text. A 500 ms
  silence boundary is cheaper and more accurate.
- **Sentence streaming for TTS.** A 30 s paragraph synthesized before the first
  word plays feels broken; per-sentence streaming fixes the perceived latency.

# Connections
- **Consumes:** `audio-frame` from the desktop UI over the media socket;
  `permission-decision` for `voice.transcribe` and `voice.speak`.
- **Produces:** `voice-transcription-text` to `agent`; `audio-frame` playback
  to the UI; `tool-event` to the transcript.

# Open Questions
Operator decision already listed in the build plan: no wake word in v1. This
card assumes push-to-talk only.

# Implementation Notes
- **Mic permission failure is typed.** `AudioDeviceUnavailable` names the device
  and the fix; it is not a silent empty transcript.
- **No transcript persistence by default.** The transcript lives in the session
  and in the UI; writing it to `memory/` is an explicit agent action through the
  memory server, subject to the same gate.
- **Device hot-plug.** A removed device ends the utterance with
  `AudioDeviceLost`; the next PTT re-enumerates.
- **The media socket carries no consent.** A frame cannot approve anything; a
  consent answer is a control message.
