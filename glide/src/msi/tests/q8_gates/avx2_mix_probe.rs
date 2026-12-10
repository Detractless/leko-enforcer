//! Instruction-mix probe for the avx2 tile: each loop is one 4-K group of the current tile with
//! parts removed, written in asm so the compiler cannot reshape it. Prints MACs per ns.
#![cfg(target_arch = "x86_64")]
use std::arch::asm;
use std::time::Instant;

const ITERS: u64 = 20_000_000;

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_full(n: u64, p: *const u8) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm10, qword ptr [{p}+64]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm4, ymm4, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm5, ymm5, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_nocvt(n: u64, p: *const u8) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpbroadcastq ymm10, qword ptr [{p}+64]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm4, ymm4, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm5, ymm5, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_nobcast(n: u64, p: *const u8) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15",
            "vpmaddwd ymm14, ymm8, ymm11",
            "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm11",
            "vpaddd ymm3, ymm3, ymm15",
            "vpmaddwd ymm14, ymm8, ymm12",
            "vpaddd ymm4, ymm4, ymm14",
            "vpmaddwd ymm15, ymm9, ymm12",
            "vpaddd ymm5, ymm5, ymm15",
            "vpmaddwd ymm14, ymm8, ymm13",
            "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm13",
            "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_pure(n: u64, p: *const u8) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15",
            "vpmaddwd ymm14, ymm8, ymm11",
            "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm11",
            "vpaddd ymm3, ymm3, ymm15",
            "vpmaddwd ymm14, ymm8, ymm12",
            "vpaddd ymm4, ymm4, ymm14",
            "vpmaddwd ymm15, ymm9, ymm12",
            "vpaddd ymm5, ymm5, ymm15",
            "vpmaddwd ymm14, ymm8, ymm13",
            "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm13",
            "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

/// 16 groups then the hadd/cvt/scale/fma epilogue of 4 rows, per block (acc stays in ymm0-3
/// only for timing, so values are junk).
#[target_feature(enable = "avx2,fma")]
unsafe fn blk_full(n: u64, p: *const u8) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vmovups ymm11, ymmword ptr [{p}+192]",
            "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "mov {g}, 16",
            "3:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]",
            "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm10, qword ptr [{p}+64]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm4, ymm4, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm5, ymm5, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm7, ymm7, ymm15",
            "dec {g}",
            "jnz 3b",
            "vphaddd ymm12, ymm0, ymm1",
            "vcvtdq2ps ymm12, ymm12",
            "vbroadcastss ymm13, dword ptr [{p}+128]",
            "vmulps ymm13, ymm13, ymm11",
            "vfmadd231ps ymm0, ymm12, ymm13",
            "vphaddd ymm12, ymm2, ymm3",
            "vcvtdq2ps ymm12, ymm12",
            "vbroadcastss ymm13, dword ptr [{p}+132]",
            "vmulps ymm13, ymm13, ymm11",
            "vfmadd231ps ymm1, ymm12, ymm13",
            "vphaddd ymm12, ymm4, ymm5",
            "vcvtdq2ps ymm12, ymm12",
            "vbroadcastss ymm13, dword ptr [{p}+136]",
            "vmulps ymm13, ymm13, ymm11",
            "vfmadd231ps ymm2, ymm12, ymm13",
            "vphaddd ymm12, ymm6, ymm7",
            "vcvtdq2ps ymm12, ymm12",
            "vbroadcastss ymm13, dword ptr [{p}+140]",
            "vmulps ymm13, ymm13, ymm11",
            "vfmadd231ps ymm3, ymm12, ymm13",
            "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            g = out(reg) _,
            p = in(reg) p,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

pub fn run_all() {
    use std::arch::is_x86_feature_detected as has;
    if !(has!("avx2") && has!("fma")) {
        return;
    }
    let buf = vec![1u8; 512];
    let probes: [(&str, unsafe fn(u64, *const u8), u64); 5] = [
        ("grp4_full", grp4_full, 128),
        ("grp4_nocvt", grp4_nocvt, 128),
        ("grp4_nobcast", grp4_nobcast, 128),
        ("grp4_pure", grp4_pure, 128),
        ("blk_full", blk_full, 128 * 16),
    ];
    for (name, f, macs) in probes {
        let iters = if name == "blk_full" { ITERS / 16 } else { ITERS };
        let mut best = f64::MAX;
        for _ in 0..5 {
            let t = Instant::now();
            // SAFETY: avx2 and fma are present; buf covers every address the loops read.
            unsafe { f(iters, buf.as_ptr()) };
            best = best.min(t.elapsed().as_nanos() as f64);
        }
        println!("Q8_PROBE {{\"shape\":\"mix\",\"kernel\":\"{name}\",\"threads\":1,\"mac_per_ns\":{:.2}}}", (iters * macs) as f64 / best);
    }
}
