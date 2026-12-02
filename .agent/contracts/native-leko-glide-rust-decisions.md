# Decision page: native-leko-glide-rust

Four choices are yours (plus one workspace placement note). Each has one recommended answer. Pick, change, or ignore an item by editing this file before you type `/contract open native-leko-glide-rust`.

1. **FP16 vs. INT8 quantization selection criteria.**
   - Disk currently has ~9.1 GiB free (`96%` used); stock `GLiDE-0.4B` BF16 weights are ~790 MB (`model-00001-of-00001.safetensors` + `readout.safetensors`).
   - **Recommended:** Export both FP16 (~790 MB) and dynamic INT8 (~400 MB) offline in `tools/glide-export/`, deleting FP32 intermediates (~1.58 GB) immediately after conversion if free disk drops below 4 GiB. Select **INT8** if it passes all parity gates (328-case Pass K: 36/36 Tier 1, 0/20 Tier 1 FPs, 0/64 dangerous stress actions, 12/12 reversals, 4/4 immediate aborts; `decision_engine.py` ALLOW/BLOCK parity; `max |prob_diff| <= 0.01` vs BF16 PyTorch), otherwise fall back to **FP16**.

2. **Permanent local ONNX model path.**
   - **Recommended:** `~/Library/Application Support/Leko/models/glide-0.4b-onnx/` on macOS (`$XDG_DATA_HOME/leko/models/glide-0.4b-onnx/` on Linux, `%LOCALAPPDATA%\Leko\models\glide-0.4b-onnx/` on Windows), overridable by `LEKO_GLIDE_ONNX_DIR`. Contents: `model.onnx` (with external data if needed), `tokenizer.json` (ModernBERT 2.13 MB), `decision_config.json`, and `manifest.json` (with SHA-256 digests). Zero runtime network downloads; missing or corrupt files fail closed.

3. **Execution provider default.**
   - **Recommended:** Default to **`CPUExecutionProvider`** across macOS, Windows, and Linux, and keep **`CoreMLExecutionProvider`** opt-in (`LEKO_GLIDE_EP=coreml` or builder flag) until benchmarked across cold/warm reload + inference. With Handy-style ~0 MB idle unload, CoreML can re-incur graph compilation overhead on each reload, whereas CPU EP is deterministic and portable.

4. **Workspace folder placement (and repo note).**
   - **Recommended:** Add the shared crate at `glide/` (`leko-glide`, member in `Cargo.toml`) with `glide/src/` <= 8 files (each < 350 lines), and place the offline exporter at `tools/glide-export/` (outside the shipped Rust runtime; `tools/` currently holds only `contract-runtime/`). Keep `src/daemon/`, `src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, and `voice/normalization/` byte-identical to `main`.
   - **Repo location note:** This thread's active workspace is the scratch folder; before running `/contract open native-leko-glide-rust` and implementing, copy/open this contract on a fresh branch/worktree in `/Users/calibro/Projects/leko-enforcer` without touching live LaunchAgents, running services, or port 8765.
