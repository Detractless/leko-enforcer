use std::ffi::c_void;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_metal::{
    MTLBinaryArchive, MTLBinaryArchiveDescriptor, MTLCommandBuffer, MTLCommandEncoder,
    MTLCommandQueue, MTLComputeCommandEncoder, MTLComputePipelineDescriptor,
    MTLComputePipelineState, MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary,
    MTLPipelineOption, MTLResourceOptions,
};

use crate::types::DecisionError;

const SHADER_SOURCE: &str = include_str!("shaders.metal");

/// Holds Metal device, command queue, compiled compute pipelines, and `MTLBinaryArchive` cache.
pub struct MetalContext {
    pub device: Retained<ProtocolObject<dyn MTLDevice>>,
    pub queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    pub pso_embed_norm: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub pso_layer_norm: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub pso_gemm_nt: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub pso_rope_qkv: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub pso_attn: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub pso_geglu: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub pso_pool_last2: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
}

fn make_pso(
    device: &ProtocolObject<dyn MTLDevice>,
    lib: &ProtocolObject<dyn MTLLibrary>,
    fn_name: &str,
    archive: Option<&ProtocolObject<dyn MTLBinaryArchive>>,
) -> Result<Retained<ProtocolObject<dyn MTLComputePipelineState>>, DecisionError> {
    let name_ns = NSString::from_str(fn_name);
    let func = lib
        .newFunctionWithName(&name_ns)
        .ok_or_else(|| DecisionError::Runtime(format!("missing Metal function {fn_name}")))?;
    let desc = MTLComputePipelineDescriptor::new();
    desc.setComputeFunction(Some(&func));
    if let Some(arch) = archive {
        let arr = NSArray::from_slice(&[arch]);
        desc.setBinaryArchives(Some(&arr));
    }
    device
        .newComputePipelineStateWithDescriptor_options_reflection_error(
            &desc,
            MTLPipelineOption::None,
            None,
        )
        .map_err(|e| DecisionError::Runtime(format!("pipeline {fn_name} failed: {e}")))
}

impl MetalContext {
    /// Initialize Metal device, queue, and pipelines, caching compiled binaries via `MTLBinaryArchive`.
    pub fn new(archive_path: &Path) -> Result<Self, DecisionError> {
        let device = MTLCreateSystemDefaultDevice()
            .ok_or_else(|| DecisionError::Runtime("no Metal GPU device available".to_string()))?;
        let queue = device
            .newCommandQueue()
            .ok_or_else(|| DecisionError::Runtime("failed to create MTLCommandQueue".to_string()))?;

        let src_ns = NSString::from_str(SHADER_SOURCE);
        let lib = device
            .newLibraryWithSource_options_error(&src_ns, None)
            .map_err(|e| DecisionError::Runtime(format!("Metal shader compile failed: {e}")))?;

        let archive_url = NSURL::fileURLWithPath(&NSString::from_str(
            &archive_path.to_string_lossy(),
        ));
        let mut loaded_archive: Option<Retained<ProtocolObject<dyn MTLBinaryArchive>>> = None;
        if archive_path.is_file() {
            let desc = MTLBinaryArchiveDescriptor::new();
            desc.setUrl(Some(&archive_url));
            if let Ok(arch) = device.newBinaryArchiveWithDescriptor_error(&desc) {
                loaded_archive = Some(arch);
            }
        }

        let arch_ref = loaded_archive.as_deref();
        let pso_embed_norm = make_pso(&device, &lib, "embed_and_norm", arch_ref)?;
        let pso_layer_norm = make_pso(&device, &lib, "layer_norm_no_bias", arch_ref)?;
        let pso_gemm_nt = make_pso(&device, &lib, "gemm_nt_f32_f16", arch_ref)?;
        let pso_rope_qkv = make_pso(&device, &lib, "rope_qkv", arch_ref)?;
        let pso_attn = make_pso(&device, &lib, "attn_bidirectional", arch_ref)?;
        let pso_geglu = make_pso(&device, &lib, "geglu_exact", arch_ref)?;
        let pso_pool_last2 = make_pso(&device, &lib, "pool_last2", arch_ref)?;

        if loaded_archive.is_none() {
            let desc = MTLBinaryArchiveDescriptor::new();
            if let Ok(arch) = device.newBinaryArchiveWithDescriptor_error(&desc) {
                for fn_name in [
                    "embed_and_norm",
                    "layer_norm_no_bias",
                    "gemm_nt_f32_f16",
                    "rope_qkv",
                    "attn_bidirectional",
                    "geglu_exact",
                    "pool_last2",
                ] {
                    let name_ns = NSString::from_str(fn_name);
                    if let Some(func) = lib.newFunctionWithName(&name_ns) {
                        let pdesc = MTLComputePipelineDescriptor::new();
                        pdesc.setComputeFunction(Some(&func));
                        let _ = arch.addComputePipelineFunctionsWithDescriptor_error(&pdesc);
                    }
                }
                let _ = arch.serializeToURL_error(&archive_url);
            }
        }

        Ok(Self {
            device,
            queue,
            pso_embed_norm,
            pso_layer_norm,
            pso_gemm_nt,
            pso_rope_qkv,
            pso_attn,
            pso_geglu,
            pso_pool_last2,
        })
    }

    /// Wrap a 16 KiB-aligned `mmap` payload pointer in a zero-copy `MTLBuffer`.
    pub unsafe fn wrap_no_copy(
        &self,
        ptr: *const u8,
        len: usize,
    ) -> Result<Retained<ProtocolObject<dyn objc2_metal::MTLBuffer>>, DecisionError> {
        let nn = NonNull::new(ptr as *mut c_void)
            .ok_or_else(|| DecisionError::Runtime("null mmap pointer".to_string()))?;
        self.device
            .newBufferWithBytesNoCopy_length_options_deallocator(
                nn,
                len,
                MTLResourceOptions::StorageModeShared,
                None,
            )
            .ok_or_else(|| {
                DecisionError::Runtime("newBufferWithBytesNoCopy failed (check 16 KiB alignment)".to_string())
            })
    }
}

/// Env flag for opt-in per-stage GPU timing (profiling only; production never sets it).
pub const GPU_STAGES_ENV: &str = "LEKO_GLIDE_GPU_STAGES";

type CmdBuf = Retained<ProtocolObject<dyn MTLCommandBuffer>>;
type Encoder = Retained<ProtocolObject<dyn MTLComputeCommandEncoder>>;

/// True when `LEKO_GLIDE_GPU_STAGES=1`; read once per process.
pub fn gpu_stages_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(GPU_STAGES_ENV).is_ok_and(|v| v == "1"))
}

fn open_encoder(queue: &ProtocolObject<dyn MTLCommandQueue>) -> Result<(CmdBuf, Encoder), DecisionError> {
    let cmd = queue
        .commandBuffer()
        .ok_or_else(|| DecisionError::Runtime("commandBuffer failed".to_string()))?;
    let enc = cmd
        .computeCommandEncoder()
        .ok_or_else(|| DecisionError::Runtime("computeCommandEncoder failed".to_string()))?;
    Ok((cmd, enc))
}

/// Records one Metal forward pass.
/// Default: one command buffer and one compute encoder for the whole pass, exactly as before.
/// With `LEKO_GLIDE_GPU_STAGES=1`: every `stage` call gets its own command buffer, GPU time
/// (`GPUEndTime - GPUStartTime`) is summed per stage name, and one JSON line per forward is
/// printed to stderr, prefixed `glide-gpu-stages `.
pub struct StageEncoder<'q> {
    queue: &'q ProtocolObject<dyn MTLCommandQueue>,
    timed: bool,
    cmd: CmdBuf,
    enc: Encoder,
    current: Option<&'static str>,
    done: Vec<(&'static str, CmdBuf)>,
}

impl<'q> StageEncoder<'q> {
    pub fn begin(queue: &'q ProtocolObject<dyn MTLCommandQueue>) -> Result<Self, DecisionError> {
        let (cmd, enc) = open_encoder(queue)?;
        let timed = gpu_stages_enabled();
        Ok(Self { queue, timed, cmd, enc, current: None, done: Vec::new() })
    }

    /// Encoder for the next dispatch, labeled `name`. Untimed: always the same encoder.
    pub fn stage(
        &mut self,
        name: &'static str,
    ) -> Result<&ProtocolObject<dyn MTLComputeCommandEncoder>, DecisionError> {
        if self.timed {
            if let Some(prev) = self.current.replace(name) {
                self.enc.endEncoding();
                self.cmd.commit();
                let (cmd, enc) = open_encoder(self.queue)?;
                self.enc = enc;
                let old = std::mem::replace(&mut self.cmd, cmd);
                self.done.push((prev, old));
            }
        }
        Ok(&self.enc)
    }

    /// End encoding, commit, and wait for the GPU. Timed: print the per-stage report.
    pub fn finish(self, batch: usize, seq_len: usize) {
        let Self { timed, cmd, enc, current, mut done, .. } = self;
        enc.endEncoding();
        cmd.commit();
        cmd.waitUntilCompleted();
        if !timed {
            return;
        }
        if let Some(name) = current {
            done.push((name, cmd));
        }
        report_stages(&done, batch, seq_len);
    }
}

fn report_stages(done: &[(&'static str, CmdBuf)], batch: usize, seq_len: usize) {
    let mut stages = serde_json::Map::new();
    let mut total = 0.0_f64;
    for (name, cmd) in done {
        cmd.waitUntilCompleted();
        let ms = (cmd.GPUEndTime() - cmd.GPUStartTime()) * 1000.0;
        total += ms;
        let prev = stages.get(*name).and_then(|v| v.as_f64()).unwrap_or(0.0);
        stages.insert((*name).to_string(), serde_json::json!(prev + ms));
    }
    let line = serde_json::json!({
        "batch": batch,
        "seq_len": seq_len,
        "command_buffers": done.len(),
        "gpu_total_ms": total,
        "stages_ms": stages,
    });
    eprintln!("glide-gpu-stages {line}");
}
