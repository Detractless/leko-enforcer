# Decision page: native-leko-rust-daemon

Three choices are yours. Each has one recommended answer. Pick, change, or ignore an item by editing this file before you type `/contract open native-leko-rust-daemon`.

1. **Default macOS Execution Provider for the `leko-glide` child worker (`coreml` vs `cpu`).**
   - AC-005 measured `CoreMLExecutionProvider` at `473 MB` active RAM (vs `799 MB` on CPU) with `2.71 s` cold load and `279.4 ms` warm inference.
   - **Recommended:** Default to **`coreml`** on macOS (`LEKO_GLIDE_EP=coreml`, overridable via env), with automatic `CPUExecutionProvider` fallback on Windows and Linux.

2. **Python `src/daemon/` retirement timing.**
   - **Recommended:** **Keep `src/daemon/` intact during this contract** and delete it in a small cleanup right after live `com.leko.daemon` cutover is verified, so `main` retains an instant rollback path.

3. **Subprocess & Vision handling (`extract-single-page.mjs`, `tesseract`, `marqo-384-int8.onnx`).**
   - **Recommended:** Invoke `extract-single-page.mjs` (`node`, 10s timeout) and `tesseract` (`/opt/homebrew/bin/tesseract`, 5s timeout) as on-demand subprocesses (0 MB idle), and gate `marqo-384-int8.onnx` vision behind `LEKO_DAEMON_VISION=0` (off by default) so `leko-daemon` never holds extra ONNX models in RAM.
