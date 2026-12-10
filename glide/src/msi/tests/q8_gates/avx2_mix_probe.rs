//! Instruction-mix probe for the avx2 tile: each loop is one 4-K group (or a 16-group block) of
//! the tile with parts removed, written in asm so the compiler cannot reshape it. Prints MACs per ns.
#![cfg(target_arch = "x86_64")]
use std::arch::asm;
use std::time::Instant;

const ITERS: u64 = 20_000_000;

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_full(n: u64, p: *const u8, q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vmovups ymm11, ymmword ptr [{q}]", "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1", "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3", "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5", "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm10, qword ptr [{p}+64]", "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14", "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15", "vpbroadcastq ymm10, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]", "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm4, ymm4, ymm14", "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm5, ymm5, ymm15", "vpbroadcastq ymm10, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            q = in(reg) q,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_rot(n: u64, p: *const u8, q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vmovups ymm11, ymmword ptr [{q}]", "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1", "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3", "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5", "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm10, qword ptr [{p}+64]", "vpmaddwd ymm12, ymm8, ymm10",
            "vpmaddwd ymm13, ymm9, ymm10", "vpaddd ymm0, ymm0, ymm12",
            "vpaddd ymm1, ymm1, ymm13", "vpbroadcastq ymm11, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm11", "vpmaddwd ymm15, ymm9, ymm11",
            "vpaddd ymm2, ymm2, ymm14", "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]", "vpmaddwd ymm12, ymm8, ymm10",
            "vpmaddwd ymm13, ymm9, ymm10", "vpaddd ymm4, ymm4, ymm12",
            "vpaddd ymm5, ymm5, ymm13", "vpbroadcastq ymm11, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm11", "vpmaddwd ymm15, ymm9, ymm11",
            "vpaddd ymm6, ymm6, ymm14", "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            q = in(reg) q,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn grp4_pure(n: u64, p: *const u8, q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vmovups ymm11, ymmword ptr [{q}]", "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1", "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3", "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5", "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm0, ymm0, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm1, ymm1, ymm15",
            "vpmaddwd ymm14, ymm8, ymm11", "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm11", "vpaddd ymm3, ymm3, ymm15",
            "vpmaddwd ymm14, ymm8, ymm12", "vpaddd ymm4, ymm4, ymm14",
            "vpmaddwd ymm15, ymm9, ymm12", "vpaddd ymm5, ymm5, ymm15",
            "vpmaddwd ymm14, ymm8, ymm13", "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm13", "vpaddd ymm7, ymm7, ymm15",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            p = in(reg) p,
            q = in(reg) q,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn grp6_full(n: u64, p: *const u8, _q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm12, xmmword ptr [{p}]", "vpmovsxbw ymm13, xmmword ptr [{p}+16]",
            "vpxor ymm0, ymm0, ymm0", "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2", "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4", "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6", "vpxor ymm7, ymm7, ymm7",
            "vpxor ymm8, ymm8, ymm8", "vpxor ymm9, ymm9, ymm9",
            "vpxor ymm10, ymm10, ymm10", "vpxor ymm11, ymm11, ymm11",
            "2:",
            "vpmovsxbw ymm12, xmmword ptr [{p}]", "vpmovsxbw ymm13, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm14, qword ptr [{p}+64]", "vpmaddwd ymm15, ymm12, ymm14",
            "vpaddd ymm0, ymm0, ymm15", "vpmaddwd ymm15, ymm13, ymm14",
            "vpaddd ymm1, ymm1, ymm15", "vpbroadcastq ymm14, qword ptr [{p}+72]",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm2, ymm2, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm14, qword ptr [{p}+80]", "vpmaddwd ymm15, ymm12, ymm14",
            "vpaddd ymm4, ymm4, ymm15", "vpmaddwd ymm15, ymm13, ymm14",
            "vpaddd ymm5, ymm5, ymm15", "vpbroadcastq ymm14, qword ptr [{p}+88]",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm6, ymm6, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm7, ymm7, ymm15",
            "vpbroadcastq ymm14, qword ptr [{p}+96]", "vpmaddwd ymm15, ymm12, ymm14",
            "vpaddd ymm8, ymm8, ymm15", "vpmaddwd ymm15, ymm13, ymm14",
            "vpaddd ymm9, ymm9, ymm15", "vpbroadcastq ymm14, qword ptr [{p}+104]",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm10, ymm10, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm11, ymm11, ymm15",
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
unsafe fn grp6_pure(n: u64, p: *const u8, _q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm12, xmmword ptr [{p}]", "vpmovsxbw ymm13, xmmword ptr [{p}+16]",
            "vpxor ymm0, ymm0, ymm0", "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2", "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4", "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6", "vpxor ymm7, ymm7, ymm7",
            "vpxor ymm8, ymm8, ymm8", "vpxor ymm9, ymm9, ymm9",
            "vpxor ymm10, ymm10, ymm10", "vpxor ymm11, ymm11, ymm11",
            "2:",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm0, ymm0, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm1, ymm1, ymm15",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm2, ymm2, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm3, ymm3, ymm15",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm4, ymm4, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm5, ymm5, ymm15",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm6, ymm6, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm7, ymm7, ymm15",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm8, ymm8, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm9, ymm9, ymm15",
            "vpmaddwd ymm15, ymm12, ymm14", "vpaddd ymm10, ymm10, ymm15",
            "vpmaddwd ymm15, ymm13, ymm14", "vpaddd ymm11, ymm11, ymm15",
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
unsafe fn blk4_noepi(n: u64, p: *const u8, q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vmovups ymm11, ymmword ptr [{q}]", "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1", "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3", "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5", "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "mov {g}, 16",
            "3:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm10, qword ptr [{p}+64]", "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14", "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15", "vpbroadcastq ymm10, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]", "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm4, ymm4, ymm14", "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm5, ymm5, ymm15", "vpbroadcastq ymm10, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm7, ymm7, ymm15",
            "dec {g}",
            "jnz 3b",

            "vpxor ymm0, ymm0, ymm0", "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2", "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4", "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6", "vpxor ymm7, ymm7, ymm7",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            g = out(reg) _,
            p = in(reg) p,
            q = in(reg) q,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _, out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack)
        );
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn blk4_epi(n: u64, p: *const u8, q: *const f32) {
    unsafe {
        asm!(
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vmovups ymm11, ymmword ptr [{q}]", "vpxor ymm0, ymm0, ymm0",
            "vpxor ymm1, ymm1, ymm1", "vpxor ymm2, ymm2, ymm2",
            "vpxor ymm3, ymm3, ymm3", "vpxor ymm4, ymm4, ymm4",
            "vpxor ymm5, ymm5, ymm5", "vpxor ymm6, ymm6, ymm6",
            "vpxor ymm7, ymm7, ymm7",
            "2:",
            "mov {g}, 16",
            "3:",
            "vpmovsxbw ymm8, xmmword ptr [{p}]", "vpmovsxbw ymm9, xmmword ptr [{p}+16]",
            "vpbroadcastq ymm10, qword ptr [{p}+64]", "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm0, ymm0, ymm14", "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm1, ymm1, ymm15", "vpbroadcastq ymm10, qword ptr [{p}+72]",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm2, ymm2, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm3, ymm3, ymm15",
            "vpbroadcastq ymm10, qword ptr [{p}+80]", "vpmaddwd ymm14, ymm8, ymm10",
            "vpaddd ymm4, ymm4, ymm14", "vpmaddwd ymm15, ymm9, ymm10",
            "vpaddd ymm5, ymm5, ymm15", "vpbroadcastq ymm10, qword ptr [{p}+88]",
            "vpmaddwd ymm14, ymm8, ymm10", "vpaddd ymm6, ymm6, ymm14",
            "vpmaddwd ymm15, ymm9, ymm10", "vpaddd ymm7, ymm7, ymm15",
            "dec {g}",
            "jnz 3b",
            "vphaddd ymm12, ymm0, ymm1", "vcvtdq2ps ymm12, ymm12",
            "vbroadcastss ymm13, dword ptr [{q}+0]", "vmulps ymm13, ymm13, ymm11",
            "vfmadd231ps ymm0, ymm12, ymm13", "vphaddd ymm12, ymm2, ymm3",
            "vcvtdq2ps ymm12, ymm12", "vbroadcastss ymm13, dword ptr [{q}+4]",
            "vmulps ymm13, ymm13, ymm11", "vfmadd231ps ymm1, ymm12, ymm13",
            "vphaddd ymm12, ymm4, ymm5", "vcvtdq2ps ymm12, ymm12",
            "vbroadcastss ymm13, dword ptr [{q}+8]", "vmulps ymm13, ymm13, ymm11",
            "vfmadd231ps ymm2, ymm12, ymm13", "vphaddd ymm12, ymm6, ymm7",
            "vcvtdq2ps ymm12, ymm12", "vbroadcastss ymm13, dword ptr [{q}+12]",
            "vmulps ymm13, ymm13, ymm11", "vfmadd231ps ymm3, ymm12, ymm13",
            "vpxor ymm0, ymm0, ymm0", "vpxor ymm1, ymm1, ymm1",
            "vpxor ymm2, ymm2, ymm2", "vpxor ymm3, ymm3, ymm3",
            "vpxor ymm4, ymm4, ymm4", "vpxor ymm5, ymm5, ymm5",
            "vpxor ymm6, ymm6, ymm6", "vpxor ymm7, ymm7, ymm7",
            "dec {n}",
            "jnz 2b",
            n = inout(reg) n => _,
            g = out(reg) _,
            p = in(reg) p,
            q = in(reg) q,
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
    let scales = vec![1.0f32; 64];
    let probes: [(&str, unsafe fn(u64, *const u8, *const f32), u64, u64); 7] = [
        ("grp4_full", grp4_full, 128, 1),
        ("grp4_rot", grp4_rot, 128, 1),
        ("grp4_pure", grp4_pure, 128, 1),
        ("grp6_full", grp6_full, 192, 1),
        ("grp6_pure", grp6_pure, 192, 1),
        ("blk4_noepi", blk4_noepi, 2048, 16),
        ("blk4_epi", blk4_epi, 2048, 16),
    ];
    for (name, f, macs, div) in probes {
        let iters = ITERS / div;
        let mut best = f64::MAX;
        for _ in 0..5 {
            let t = Instant::now();
            // SAFETY: avx2 and fma are present; buf and scales cover every address the loops read.
            unsafe { f(iters, buf.as_ptr(), scales.as_ptr()) };
            best = best.min(t.elapsed().as_nanos() as f64);
        }
        println!("Q8_PROBE {{\"shape\":\"mix\",\"kernel\":\"{name}\",\"threads\":1,\"mac_per_ns\":{:.2}}}", (iters * macs) as f64 / best);
    }
}
