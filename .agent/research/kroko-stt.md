# Kroko STT research, 2026-11-28

## Headline verdict
Use the existing Kroko ONNX transducer with sherpa-onnx, preserving the existing lazy lifecycle and deterministic text normalizer. The model is gated and has its own license; its weights are not placed in Git.

## Chosen candidates
| Component | License | Fit and evidence |
| --- | --- | --- |
| Kroko-ASR-XL-EN-Offline | Kroko Community Model License 2.1 | Model card specifies offline 16 kHz mono audio and four transducer files. |
| sherpa-onnx | Apache 2.0 | Official Python API supports offline transducers and a fresh stream per utterance. |
| Existing spoken_to_written | Repository license | Already integrated after transcription; retain it for both backends. |

Model card speed measurements use other runtimes and do not establish local sherpa-onnx latency. Training-data licensing was not verified.

## Standout finds
The model card specifies modified beam search with four active paths and four threads. The model license requires recorded acceptance and attribution, with conditions on commercial use and redistribution.

## Dead-end registry
MLX Phonon is a separate model and runtime, so its generate interface cannot directly load the Kroko ONNX files. Sherpa benchmark claims from other runtimes do not establish performance here.

## Build versus borrow
Adopt sherpa-onnx and the supplied weights. Adapt the existing lifecycle and normalizer. Build a small backend selector and model adapter.

## Recommended next actions
Install the runtime, copy model files locally without publishing them, verify real inference, and run the project checks.

## Sources
- https://huggingface.co/Banafo/Kroko-ASR-XL-EN-Offline
- https://huggingface.co/Banafo/Kroko-ASR-XL-EN-Offline/blob/main/LICENSE-2.1.txt
- https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/python/sherpa_onnx/offline_recognizer.py
- https://github.com/k2-fsa/sherpa-onnx/blob/master/LICENSE
