use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ort::environment::Environment;
use ort::ep;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;

use crate::model_store::{resolve_model_dir, validate_model_dir, warm_model_file};
use crate::prompt::Prompter;
use crate::scoring::{build_choice_result, build_noul_result, Scorer};
use crate::tokenizer::GlideTokenizer;
use crate::types::{
    ChoiceRequest, ChoiceResult, DecisionConfig, DecisionError, ExecutionProvider, GlideConfig,
    NoulRequest, NoulResult,
};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn shared_ort_env() -> Result<Arc<Environment>, DecisionError> {
    static ENV: OnceLock<Result<Arc<Environment>, String>> = OnceLock::new();
    match ENV.get_or_init(|| {
        ort::init()
            .with_name("leko-glide")
            .build()
            .map(Arc::new)
            .map_err(|e| format!("ort init failed: {e}"))
    }) {
        Ok(env) => Ok(Arc::clone(env)),
        Err(msg) => Err(DecisionError::Runtime(msg.clone())),
    }
}

/// ONNX Runtime GLiDE engine with configurable idle unload and 1 MiB OS page-cache pre-warming.
pub struct GlideEngine {
    config: GlideConfig,
    model_path: PathBuf,
    decision_cfg: DecisionConfig,
    prompter: Prompter,
    tokenizer: GlideTokenizer,
    env: Arc<Environment>,
    session: Mutex<Option<Session>>,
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
        let (_, decision_cfg, tok_path, model_path) = validate_model_dir(
            &dir,
            config.model_filename.as_deref(),
            config.verify_sha256,
        )?;
        let prompter = Prompter::from_config(&decision_cfg)?;
        let tokenizer = GlideTokenizer::from_file(&tok_path, Some(&decision_cfg))?;
        let env = shared_ort_env()?;

        let engine = Arc::new(Self {
            config,
            model_path,
            decision_cfg,
            prompter,
            tokenizer,
            env,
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
        warm_model_file(self.model_path.clone())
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

    fn build_session(&self) -> Result<Session, DecisionError> {
        let mut builder = Session::builder(&self.env)
            .map_err(|e| DecisionError::Runtime(format!("session builder failed: {e}")))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| DecisionError::Runtime(format!("opt level failed: {e}")))?
            .with_intra_threads(self.config.intra_threads)
            .map_err(|e| DecisionError::Runtime(format!("intra_threads failed: {e}")))?;

        builder = match self.config.execution_provider {
            ExecutionProvider::Cpu => builder
                .with_execution_providers([ep::CPU::default().build()])
                .map_err(|e| DecisionError::Runtime(format!("CPU EP failed: {e}")))?,
            ExecutionProvider::CoreMl => {
                #[cfg(target_os = "macos")]
                {
                    builder
                        .with_execution_providers([
                            ep::CoreML::default().build(),
                            ep::CPU::default().build(),
                        ])
                        .map_err(|e| DecisionError::Runtime(format!("CoreML EP failed: {e}")))?
                }
                #[cfg(not(target_os = "macos"))]
                {
                    builder
                        .with_execution_providers([ep::CPU::default().build()])
                        .map_err(|e| DecisionError::Runtime(format!("CPU EP failed: {e}")))?
                }
            }
        };

        builder.commit_from_file(&self.model_path).map_err(|e| {
            DecisionError::CorruptModel(format!(
                "failed to load ONNX session {}: {e}",
                self.model_path.display()
            ))
        })
    }

    /// Explicitly ensure the ONNX Runtime session is loaded and return load duration in ms.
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

    fn run_prompt(&self, prompt: &str) -> Result<(Vec<f32>, f64), DecisionError> {
        let (ids, mask) = self.tokenizer.encode_batch_left_padded(&[prompt])?;
        let mut guard = self.session.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            *guard = Some(self.build_session()?);
        }
        let session = guard.as_mut().expect("session populated");
        let started = Instant::now();
        let ids_ref = TensorRef::from_array_view(&ids)
            .map_err(|e| DecisionError::Runtime(format!("tensor input_ids failed: {e}")))?;
        let mask_ref = TensorRef::from_array_view(&mask)
            .map_err(|e| DecisionError::Runtime(format!("tensor attention_mask failed: {e}")))?;
        let outputs = session
            .run(ort::inputs!["input_ids" => ids_ref, "attention_mask" => mask_ref])
            .map_err(|e| DecisionError::Runtime(format!("ONNX inference failed: {e}")))?;
        let logits_arr = outputs["logits"]
            .try_extract_array::<f32>()
            .map_err(|e| DecisionError::Runtime(format!("extract logits failed: {e}")))?;
        let row: Vec<f32> = logits_arr.iter().copied().collect();
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.generation.fetch_add(1, Ordering::Release);
        self.last_used_ms.store(now_epoch_ms(), Ordering::Release);
        Ok((row, elapsed_ms))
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
        let (logits, latency_ms) = self.run_prompt(&prompt)?;
        build_choice_result(&keys, &logits, self.decision_cfg.temperature, latency_ms)
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        let (prompt, _) = self.prompter.format_noul(req)?;
        let (logits, latency_ms) = self.run_prompt(&prompt)?;
        build_noul_result(&logits, self.decision_cfg.temperature, latency_ms)
    }
}
