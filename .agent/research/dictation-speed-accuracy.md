# Long dictation speed and accuracy research

Date: 2026-11-28

## Headline verdict

Leko can keep its current Kroko XL model and improve how it groups and reconciles audio, but no available technique guarantees every word is correct. The best near-term path is to benchmark bounded, overlapping windows with a reliable join and safe fallback, then test an optional full-turn final pass for cases where its extra delay and memory are acceptable. A separate true-streaming model is a useful comparison, not a proven replacement.

The current Kroko XL package is an offline transducer. Its encoder exposes audio features and lengths but no externally visible streaming cache. Leko creates a new offline recognition stream for each chunk. A streaming recognizer requires a compatible streaming model, not just a different API call. [Kroko XL model card](https://huggingface.co/Banafo/Kroko-ASR-XL-EN-Offline); [sherpa streaming API](https://k2-fsa.github.io/sherpa/onnx/c-api/html/online_asr.html).

## What we measured locally

- Baseline full-turn Kroko matched the published references for two 39- and 63-second samples assembled from read-speech utterances. The original segmented pass had one word error in each. These are only two samples, not a measured population accuracy.
- On the 39-second sample, the error was near the start, not a cut: prefixes through 35 seconds still had it, while the full 39 seconds did not. This supports testing broader context, but does not prove exactly why the result changed.
- A 20-second overlap test had one word error on each sample. A 30-second window had one error on the shorter sample and none on the longer one. The final-window compute took 0.24 to 0.46 seconds; these were offline simulations, not live end-to-end latency measurements.
- Progressive full-prefix rechecking with a full final pass produced zero reference word errors on these same samples, with 0.77 and 1.22 seconds after release and process peak memory around 0.80 and 1.82 GB. Those figures include the model and allocations, not just rechecking overhead.
- Tests used normalized speech, but did not exercise live microphone capture or speaker isolation. Inputs were concatenated read-speech utterances, not natural extended conversation. The joining prototype is not production ready.

See the existing [decision page](../contracts/kroko-background-dictation-decisions.md) for methodology and limitations.

## Candidate approaches

| Approach | Existing evidence and fit | Main limitation |
| --- | --- | --- |
| Longer overlapping Kroko XL windows | Keeps the installed model and bounds inference size. Sherpa recommends VAD and 20 to 30 second segments to reduce long-recording memory. | The observed error was not at a boundary. More context and overlap do not guarantee correction; repeated words and missed joins need explicit handling. [Sherpa memory guidance](https://k2-fsa.github.io/sherpa/onnx/faqs/reduce-memory-usage.html) |
| Fast draft plus final full-context pass | Established two-pass ASR research supports comparing a fast pass with a later context-rich pass. Our full-turn tests corrected the two observed errors. | Different research models cannot establish Kroko results. Full decoding costs time and memory, especially at the 10-minute limit. [Google two-pass research](https://research.google/pubs/parallel-rescoring-with-transformer-for-streaming-on-device-speech-recognition/) |
| True streaming model | Maintains model state as speech arrives, avoiding repeated encoder work. Sherpa has an online API; Banafo publishes separate English streaming weights. | This is a different model, not the installed XL package. Its accuracy, memory, startup time, and speaker isolation behavior are untested on this Mac. [Banafo streaming files](https://huggingface.co/Banafo/Kroko-ASR/tree/main) |
| Cache-aware Nemotron | NVIDIA documents a 600M-parameter streaming model with encoder caches, plus a local C++ inference path. | Different model and runtime; Mac performance and accuracy here are untested. License and distribution terms require review. [NVIDIA model card](https://huggingface.co/nvidia/nemotron-speech-streaming-en-0.6b) |
| CPU memory configuration | Current sherpa documentation describes disabling ONNX Runtime CPU memory arena and memory patterns to reduce retained memory after long files. | May slow decoding; installed sherpa version and actual compatibility must be checked. It does not reduce recognition errors by itself. [Sherpa memory guidance](https://k2-fsa.github.io/sherpa/onnx/faqs/reduce-memory-usage.html) |
| Decode tuning and vocabulary hints | Kroko's reference uses modified beam search; sherpa supports transducer hotwords with that method. Leko currently uses four active paths. | Higher beam size or vocabulary hints may cost time or introduce bias. Neither fixes all ordinary word errors. Test actual model and input conditions. [Sherpa hotwords](https://k2-fsa.github.io/sherpa/onnx/hotwords/) |

## Findings that change the design

1. Silence is useful but not a complete solution. Leko currently selects a quiet 30 ms frame near its target. Quiet speech and sounds within words may also be quiet; cuts should consider speech activity and uncertainty, and uncertain joins should fall back rather than silently omit words.
2. Overlap and context solve different problems. Overlap may help near boundaries and preserve words across cuts. The error seen near the beginning of our sample was far from the cut, so increasing only a short boundary overlap is not enough to explain or fix it.
3. A common CTC stride technique discards edge logits, but Kroko XL is an RNN-T transducer. The CTC recipe is not automatically applicable. [Hugging Face CTC chunking](https://huggingface.co/blog/asr-chunking)
4. Research on speculative prefetch begins some work before speech ends, but it cannot justify executing a command from an unfinished transcript. Any early work in Leko must remain provisional; only the final accepted transcript may reach the router. [Google prefetch research](https://research.google/pubs/low-latency-speech-recognition-using-end-to-end-prefetching/)
5. Sherpa documents a potential reason for the high memory observed: ONNX Runtime's CPU arena may retain allocations after long decodes. This is a hypothesis for our observed peak, not a proven diagnosis. Test on the installed version and this machine.
6. The installed Kroko XL recognizer returned 58 token timestamps for 58 tokens in a 10-second test, but Leko currently returns only the transcript text. These timestamps could help constrain overlap joins. Their alignment accuracy is unverified and token timestamps are not automatically word timestamps. [Sherpa result API](https://k2-fsa.github.io/sherpa/onnx/c-api/html/structSherpaOnnxOfflineRecognizerResult.html)

## Dead ends and uncertainties

- Zero word errors on every recording is not a credible guarantee. Even full-turn decoding can be wrong.
- The model card describes the XL package as offline; no supported streaming state API for this installed encoder was found. Re-exporting or retraining would require model internals and permission where applicable, and could change quality.
- A short overlap does not guarantee the same result as full-context recognition. Text-only matching can remove repeated words or join the wrong occurrence.
- Silence, high confidence, or agreement between two recognizers is not proof of correctness. Avoid silently changing a finalized instruction based only on such signals.
- No provider benchmark, GPU throughput claim, or research-paper percentage predicts latency on this Mac. Measure the actual machine under the same conditions.
- No verified representative mixed-speaker or 10-minute live results exist yet. Do not enable the opt-in path by default on the present evidence.

## Licensing and provenance

The installed Kroko XL model card states a gated Kroko Community Model License 2.1, with attribution and distribution conditions; review the exact terms for the intended distribution. Its training-data licensing is not established by this research. Sherpa code and any separate model weights have their own terms.

Banafo's streaming community model card describes CC-BY-SA community weights and an Apache-2.0 engine, but exact model-file and training-data provenance should be verified before distribution. NVIDIA's Nemotron card specifies its NVIDIA Open Model License; its training-data rights and the selected local runtime's terms need separate review. These are research candidates, not a legal clearance or a decision to redistribute them.

The local benchmark used LibriSpeech read audio with published aligned references, [OpenSLR 12](https://www.openslr.org/12), CC BY 4.0. Four and ten utterances were joined for the respective samples, so results should not be represented as natural continuous-speech accuracy.

## Adopt, adapt, and build

- Adopt: existing Kroko XL and sherpa; preserve the full-recording fallback, serialized access, cancellation, capture protections, and opt-in rollout.
- Adapt: test VAD-guided 20 to 30 second overlapping windows and timestamp-aware or robust transcript alignment. Treat a failed or ambiguous join as an error or safe fallback.
- Build only where necessary: orchestration that keeps early results provisional, tracks exact audio coverage, bounds queues and memory, and never routes a tentative transcript. Evaluate an optional final full-context pass with a defined latency budget.
- Compare separately: a true-streaming model and the installed XL, with identical samples and separately measured resources. Do not swap defaults based on a model card or two samples.

## Recommended next actions

1. Assemble a representative, consented reference set: the user's natural speech, 10-, 30-, 60-second and longer turns, no-pause speech, names and dates, repetitions, quiet speech, and mixed speakers. Verify transcripts by listening; do not persist audio without an agreed handling method.
2. Measure warmed and cold end-to-end release latency, p50 and p95, word error rate and specifically boundary omissions or duplicates, CPU, peak and retained memory, and speaker-isolation success. Compare methods on the exact same samples.
3. Test 20- and 30-second windows, token-timestamp-assisted overlaps, and join failure handling against the existing full-turn baseline. First measure timestamp alignment accuracy. Add cases where the same word occurs repeatedly near a join and where no clear silence exists.
4. Independently test the current sherpa memory provider settings and model decoding settings, recording installed versions. Compare true-streaming candidates separately before adopting any.
5. Record numerical rollout gates for user approval. Keep the feature disabled by default until the approved gates and real push-to-talk checks pass.

## Benchmark and rollout across computers

1. **Run one CPU benchmark on representative machines.** Use the same Kroko XL weights, runtime version where available, audio, reference text, and capture and isolation settings. Include a lower-power x86-64 laptop, a mainstream x86-64 computer, and an ARM64 computer such as the M4. Cover the operating systems Leko intends to ship on. Report each machine against its own current full-turn baseline. The M4 result is one data point.
2. **Measure where the time goes.** For each turn record release to normalized text, capture finalization, queue time, speaker isolation, recognition, and normalization. Separate cold startup from warm turns. Compare short commands with long dictation. Track typical and slow release times, total CPU time per recording, peak memory, and capture warnings under load. Moving a calculation earlier can shorten the wait while increasing CPU use.
3. **Prioritize improvements shared by CPU devices.** Check whether the existing model warmup finishes before the first turn, whether preprocessing repeats on overlapping samples or fallback, and whether buffering or queueing is material. Optimize only a measured bottleneck. Keep identical model inputs and compare outputs before changing recognition. For long turns, evaluate bounded background work with backpressure on the slowest CPU, preserving every sample and the existing protection against other speakers. Benchmark thread settings per device class against the shipped four-thread default.
4. **Test accuracy separately and in combination.** Compare the four-path decoder with six paths, then test narrowly selected vocabulary hints with negative controls. Preserve independent reference transcripts and a held-out set by speaker or session. Score word errors plus command targets, negations, dates, and times. Finally repeat accuracy and latency measurements on the combined configuration. More decoder search may improve some words and take longer. [Kroko model card](https://huggingface.co/Banafo/Kroko-ASR-XL-EN-Offline)
5. **Choose defaults from measured results.** Look for lower release delay and fewer errors on held-out speech, with per-device results and acceptable memory and CPU use. If gains depend on hardware, select the tested configuration for that class and retain the portable CPU path elsewhere. Evaluate Core ML or another available accelerator separately using the same workload and metrics. Keep platform-specific improvements distinct in reporting.
