# Decision page: native-leko-rust-voice

Three choices are yours. Each has one recommended answer. Pick, change, or ignore an item by editing this file before you type `/contract open native-leko-rust-voice`.

1. **TTS (`ptts`) and Speaker Isolation (`alkove`) native path.**
   - Both `ptts` (`gradium/phonon-31m-en`, voice `"Zoey"`) and `alkove` are compiled PyO3 `.abi3.so` extensions with no public `crates.io` Rust crate; `alkove` is already optional/skippable in `voice/core/alkove_isolator.py`.
   - **Recommended:** Abstract TTS behind a `TtsBackend` trait with an exits-when-idle on-demand worker (0.0 MB when idle, plus `MockTts` for headless CI), and keep `alkove` speaker isolation as an optional/skippable hook (disabled by default in pure Rust, preserving `leko-audio` AEC and RMS normalization).

2. **STT (`Kroko` + `Parakeet`) runtime path.**
   - **Recommended:** Abstract STT behind an `SttBackend` trait (`sherpa-onnx` Kroko default + Parakeet 2nd-pass retry on the in-RAM audio buffer) with exits-when-idle lifecycle + 1 MiB sequential OS page-cache pre-warm (and `MockStt` for headless CI).

3. **Python `voice/` retirement timing.**
   - **Recommended:** **Keep `voice/` intact during this contract** for clean rollback, and remove `voice/` and `src/daemon/` together in a dedicated cleanup PR right after live `com.leko.pill` cutover is verified.
