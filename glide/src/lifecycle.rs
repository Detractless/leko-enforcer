use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(feature = "ort-fallback")]
use ort::environment::Environment;
#[cfg(feature = "ort-fallback")]
use ort::ep;
#[cfg(feature = "ort-fallback")]
use ort::session::builder::GraphOptimizationLevel;
#[cfg(feature = "ort-fallback")]
use ort::session::Session;
#[cfg(feature = "ort-fallback")]
use ort::value::TensorRef;

use crate::model_store::{resolve_model_dir, validate_model_dir_for, warm_model_file};
use crate::v3_asset::model_file_to_open;
use crate::msi::MsiSession;
use crate::prompt::Prompter;
use crate::scoring::{build_choice_result, build_noul_result, BatchAnswer, BatchQuestion, Scorer};
use crate::tokenizer::GlideTokenizer;
#[cfg(feature = "ort-fallback")]
use crate::types::ExecutionProvider;
use crate::types::{
    ChoiceRequest, ChoiceResult, DecisionConfig, DecisionError, GlideConfig, NoulRequest,
    NoulResult,
};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

enum LoadedBackend {
    Msi(MsiSession),
    #[cfg(feature = "ort-fallback")]
    Ort(Session),
}

/// GLiDE inference engine (MSI Metal/CPU default, optional ORT fallback) with idle unload.
pub struct GlideEngine {
    config: GlideConfig,
    model_path: PathBuf,
    warm_path: PathBuf,
    decision_cfg: DecisionConfig,
    prompter: Prompter,
    tokenizer: GlideTokenizer,
    session: Mutex<Option<LoadedBackend>>,
    last_used_ms: AtomicU64,
    generation: AtomicU64,
    unload_count: AtomicU64,
    warm_count: AtomicU64,
    stop_flag: AtomicBool,
}

impl GlideEngine {
    /// Initialize metadata, verify SHA-256 manifest, and optionally pre-warm OS page cache.
    pub fn open(config: GlideConfig) -> Result<Arc<Self>, DecisionError> {
        let dir = resolve_model_dir(config.model_dir.as_deref())?;
        let (_, decision_cfg, tok_path, model_path) = validate_model_dir_for(
            &dir,
            config.model_filename.as_deref(),
            config.verify_sha256,
            config.execution_provider,
        )?;
        let warm_path = match model_path.parent() {
            Some(d) if model_path.extension().is_some_and(|e| e == "glidem") => model_file_to_open(d, config.execution_provider),
            _ => model_path.clone(),
        };
        let prompter = Prompter::from_config(&decision_cfg)?;
        let tokenizer = GlideTokenizer::from_file(&tok_path, Some(&decision_cfg))?;

        let engine = Arc::new(Self {
            config,
            model_path,
            warm_path,
            decision_cfg,
            prompter,
            tokenizer,
            session: Mutex::new(None),
            last_used_ms: AtomicU64::new(now_epoch_ms()),
            generation: AtomicU64::new(0),
            unload_count: AtomicU64::new(0),
            warm_count: AtomicU64::new(0),
            stop_flag: AtomicBool::new(false),
        });

        if engine.config.keep_model_warm {
            engine.trigger_warm();
        }
        if let Some(timeout) = engine.config.idle_timeout {
            Self::spawn_idle_reaper(Arc::clone(&engine), timeout);
        }
        Ok(engine)
    }

    fn spawn_idle_reaper(engine: Arc<Self>, timeout: Duration) {
        let poll = timeout
            .min(Duration::from_millis(50))
            .max(Duration::from_millis(10));
        let timeout_ms = timeout.as_millis() as u64;
        thread::spawn(move || {
            while !engine.stop_flag.load(Ordering::Relaxed) {
                thread::sleep(poll);
                if engine.stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                let gen_before = engine.generation.load(Ordering::Acquire);
                let elapsed =
                    now_epoch_ms().saturating_sub(engine.last_used_ms.load(Ordering::Acquire));
                if elapsed >= timeout_ms && engine.is_loaded() {
                    let mut guard = engine.session.lock().unwrap_or_else(|p| p.into_inner());
                    if guard.is_some() && engine.generation.load(Ordering::Acquire) == gen_before {
                        *guard = None;
                        drop(guard);
                        engine.unload_count.fetch_add(1, Ordering::Relaxed);
                        if engine.config.keep_model_warm {
                            engine.trigger_warm();
                        }
                    }
                }
            }
        });
    }

    pub fn trigger_warm(&self) -> thread::JoinHandle<Result<u64, DecisionError>> {
        self.warm_count.fetch_add(1, Ordering::Relaxed);
        warm_model_file(self.warm_path.clone())
    }

    pub fn unload(&self) {
        let mut guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        if guard.take().is_some() {
            self.unload_count.fetch_add(1, Ordering::Relaxed);
            drop(guard);
            if self.config.keep_model_warm {
                self.trigger_warm();
            }
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    pub fn unload_count(&self) -> u64 {
        self.unload_count.load(Ordering::Relaxed)
    }

    pub fn warm_count(&self) -> u64 {
        self.warm_count.load(Ordering::Relaxed)
    }

    pub fn model_path(&self) -> &Path {
        &self.model_path
    }

    /// The file the warm-up reads: the file the loader opens (the v3 q8 file when it is used).
    pub fn warm_path(&self) -> &Path {
        &self.warm_path
    }

    /// The weights the loaded MSI session runs: `"q8"` when a matching `.glidem-q8` was loaded
    /// for the CPU, `"fp16"` otherwise. `None` before the model loads or on ONNX.
    pub fn msi_weights_kind(&self) -> Option<&'static str> {
        let guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(LoadedBackend::Msi(m)) = guard.as_ref() {
            Some(m.weights_kind())
        } else {
            None
        }
    }

    fn build_session(&self) -> Result<LoadedBackend, DecisionError> {
        #[cfg(feature = "ort-fallback")]
        if self.config.execution_provider == ExecutionProvider::OrtCpu {
            let env = ort::init()
                .with_name("leko-glide")
                .build()
                .map_err(|e| DecisionError::Runtime(format!("ort init failed: {e}")))?;
            let mut builder = Session::builder(&env)
                .map_err(|e| DecisionError::Runtime(format!("session builder failed: {e}")))?
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(|e| DecisionError::Runtime(format!("opt level failed: {e}")))?
                .with_intra_threads(self.config.intra_threads)
                .map_err(|e| DecisionError::Runtime(format!("intra_threads failed: {e}")))?
                .with_execution_providers([ep::CPU::default().build()])
                .map_err(|e| DecisionError::Runtime(format!("CPU EP failed: {e}")))?;
            let sess = builder.commit_from_file(&self.model_path).map_err(|e| {
                DecisionError::CorruptModel(format!(
                    "failed to load ONNX session {}: {e}",
                    self.model_path.display()
                ))
            })?;
            return Ok(LoadedBackend::Ort(sess));
        }

        let use_metal = self.config.execution_provider.uses_metal();
        Ok(LoadedBackend::Msi(MsiSession::open(&self.model_path, use_metal)?))
    }

    /// Explicitly ensure the inference session is loaded and return load duration in ms.
    pub fn ensure_loaded(&self) -> Result<f64, DecisionError> {
        let started = Instant::now();
        let mut guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            *guard = Some(self.build_session()?);
        }
        self.generation.fetch_add(1, Ordering::Release);
        self.last_used_ms.store(now_epoch_ms(), Ordering::Release);
        Ok(started.elapsed().as_secs_f64() * 1000.0)
    }

    fn run_prompts(&self, prompts: &[&str]) -> Result<(Vec<Vec<f32>>, f64), DecisionError> {
        let (ids, mask) = self.tokenizer.encode_batch_left_padded(prompts)?;
        let (batch, seq_len) = ids.dim();
        let ids_flat: Vec<i64> = ids.iter().copied().collect();
        let mask_flat: Vec<i64> = mask.iter().copied().collect();

        let mut guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            *guard = Some(self.build_session()?);
        }
        let backend = guard.as_mut().expect("session populated");
        let started = Instant::now();
        let logits_batch = match backend {
            LoadedBackend::Msi(msi) => {
                msi.forward_batch_ids(&ids_flat, &mask_flat, batch, seq_len)?
            }
            #[cfg(feature = "ort-fallback")]
            LoadedBackend::Ort(session) => {
                let ids_ref = TensorRef::from_array_view(&ids)
                    .map_err(|e| DecisionError::Runtime(format!("tensor input_ids failed: {e}")))?;
                let mask_ref = TensorRef::from_array_view(&mask)
                    .map_err(|e| DecisionError::Runtime(format!("tensor attention_mask failed: {e}")))?;
                let outputs = session
                    .run(ort::inputs!["input_ids" => ids_ref, "attention_mask" => mask_ref])
                    .map_err(|e| DecisionError::Runtime(format!("ONNX inference failed: {e}")))?;
                let arr = outputs["logits"]
                    .try_extract_array::<f32>()
                    .map_err(|e| DecisionError::Runtime(format!("extract logits failed: {e}")))?;
                let cols = arr.shape()[1];
                let flat: Vec<f32> = arr.iter().copied().collect();
                flat.chunks_exact(cols).map(|c| c.to_vec()).collect()
            }
        };
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.generation.fetch_add(1, Ordering::Release);
        self.last_used_ms.store(now_epoch_ms(), Ordering::Release);
        Ok((logits_batch, elapsed_ms))
    }

    /// Score a batch of `ChoiceRequest` items in a single forward pass.
    pub fn score_choice_batch(&self, reqs: &[ChoiceRequest]) -> Result<Vec<ChoiceResult>, DecisionError> {
        if reqs.is_empty() {
            return Ok(Vec::new());
        }
        let mut prompts = Vec::with_capacity(reqs.len());
        let mut keys_list = Vec::with_capacity(reqs.len());
        for req in reqs {
            prompts.push(self.prompter.format_choice(req)?);
            keys_list.push(req.options.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>());
        }
        let prompt_refs: Vec<&str> = prompts.iter().map(|s| s.as_str()).collect();
        let (logits_batch, total_ms) = self.run_prompts(&prompt_refs)?;
        let per_item_ms = total_ms / (reqs.len() as f64);
        let mut out = Vec::with_capacity(reqs.len());
        for (keys, logits) in keys_list.iter().zip(logits_batch.iter()) {
            out.push(build_choice_result(
                keys,
                logits,
                self.decision_cfg.temperature,
                per_item_ms,
            )?);
        }
        Ok(out)
    }
}

impl Drop for GlideEngine {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}

impl Scorer for GlideEngine {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let prompt = self.prompter.format_choice(req)?;
        let keys: Vec<String> = req.options.iter().map(|(k, _)| k.clone()).collect();
        let (mut logits, latency_ms) = self.run_prompts(&[&prompt])?;
        build_choice_result(&keys, &logits.remove(0), self.decision_cfg.temperature, latency_ms)
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        let (prompt, _) = self.prompter.format_noul(req)?;
        let (mut logits, latency_ms) = self.run_prompts(&[&prompt])?;
        build_noul_result(&logits.remove(0), self.decision_cfg.temperature, latency_ms)
    }

    /// All questions in one `run_prompts` call (one left-padded batch), then one softmax per row.
    fn score_batch(&self, questions: &[BatchQuestion]) -> Result<Vec<BatchAnswer>, DecisionError> {
        if questions.is_empty() {
            return Ok(Vec::new());
        }
        let mut prompts = Vec::with_capacity(questions.len());
        for q in questions {
            prompts.push(match q {
                BatchQuestion::Noul(req) => self.prompter.format_noul(req)?.0,
                BatchQuestion::Choice(req) => self.prompter.format_choice(req)?,
            });
        }
        let refs: Vec<&str> = prompts.iter().map(String::as_str).collect();
        let (rows, total_ms) = self.run_prompts(&refs)?;
        if rows.len() != questions.len() {
            let msg = format!("model returned {} rows for {} questions", rows.len(), questions.len());
            return Err(DecisionError::Runtime(msg));
        }
        let (temperature, per_ms) = (self.decision_cfg.temperature, total_ms / questions.len() as f64);
        let answer = |(q, logits): (&BatchQuestion, &Vec<f32>)| -> Result<BatchAnswer, DecisionError> {
            Ok(match q {
                BatchQuestion::Noul(_) => BatchAnswer::Noul(build_noul_result(logits, temperature, per_ms)?),
                BatchQuestion::Choice(req) => {
                    let keys: Vec<String> = req.options.iter().map(|(k, _)| k.clone()).collect();
                    BatchAnswer::Choice(build_choice_result(&keys, logits, temperature, per_ms)?)
                }
            })
        };
        questions.iter().zip(&rows).map(answer).collect()
    }
}
