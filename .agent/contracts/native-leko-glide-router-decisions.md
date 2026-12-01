# Decision page: native-leko-glide-router

Five choices are yours. Each has one recommended answer. Pick, change, or ignore an item by editing this file before you type `/contract open native-leko-glide-router`.

1. **The PR #73 Parakeet hook is not in this checkout.** HEAD is `bf90847`, the merge of PR #72, and there is no `parakeet` code, tag, or branch here. Recommended: give me the PR #73 ref, and meanwhile wire the retry as an injected callback pointed at the existing full-recording fallback in `voice/stt/dictation/integration.py:41`, so the Parakeet function is a one-line swap and nothing is blocked.

2. **Where the stock model lives.** Recommended: a permanent app-support directory set by `LEKO_GLIDE_MODEL_DIR`, with the local Hugging Face cache as automatic fallback and no download during tests. The deterministic fallback covers an offline or missing model.

3. **Does `__pycache__` count toward the 8-entry directory cap?** Recommended: no, because it is gitignored. Source-only counts leave exactly one free slot in `voice/routing/`, `voice/session/`, `tests/python/`, and the parent `voice/` stays at 8. This is what the evidence paths in the contract assume: `voice/routing/glide/`, `voice/session/turn_context/`, and `tests/python/glide_router/`.

4. **What the decision log records.** Recommended: the utterance text, chosen engine, probabilities, latency, and outcome in a private app-support JSONL, matching how session logs are already protected. Raw audio is never written to disk.

5. **Test command for `/contract done`.** This repo has no pytest config and uses unittest. Recommended: `python3 -m unittest discover -s tests -p 'test_*.py' -v`.
