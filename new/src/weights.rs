//! The weights of a model while it loads: read lazily from the file bytes, the matrices the GEMM reads packed into panels straight from them.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use crate::format::Desc;
use crate::gemm::PANEL;
use crate::Plan;

pub mod mapped_file;

pub struct Weights<'a> {
    descs: Vec<Desc>,
    blobs: &'a [u8],
    loaded: Vec<OnceCell<Vec<f32>>>,
}

impl<'a> Weights<'a> {
    pub fn new(descs: Vec<Desc>, blobs: &'a [u8]) -> Self {
        let loaded = descs.iter().map(|_| OnceCell::new()).collect();
        Weights { descs, blobs, loaded }
    }

    pub fn len(&self) -> usize {
        self.descs.len()
    }

    pub fn get(&self, id: usize) -> Option<&Desc> {
        self.descs.get(id)
    }

    // the whole weight as f32, dequantized on first use
    pub fn vec(&self, id: usize) -> &[f32] {
        self.loaded[id].get_or_init(|| self.descs[id].to_vec(self.blobs))
    }

    // b[k][n] at columns c0.. of a matrix of ldb columns, into panels of 8 columns, each contiguous over k, zeros past n
    fn panels(&self, id: usize, k: usize, n: usize, ldb: usize, c0: usize) -> Vec<f32> {
        let panels = n.div_ceil(PANEL);
        let mut out = vec![0f32; panels * k * PANEL];
        let d = &self.descs[id];
        for q in 0..panels {
            for kk in 0..k {
                let row = &mut out[(q * k + kk) * PANEL..][..PANEL];
                for (l, v) in row.iter_mut().enumerate().take(n - q * PANEL) {
                    *v = d.at(self.blobs, kk * ldb + c0 + q * PANEL + l);
                }
            }
        }
        out
    }
}

// the matrices the matrix kernel reads, packed once each from the file's bytes; the weights nothing reads as loaded are never built
pub fn pack(w: Weights, plans: &mut [Plan]) -> Vec<Vec<f32>> {
    let mut packed = HashMap::new();
    let mut panels: Vec<Vec<f32>> = Vec::new();
    for op in plans.iter_mut().flat_map(|p| p.ops.iter_mut()) {
        let ids: Vec<usize> = op
            .gemm_weights()
            .into_iter()
            .map(|key| {
                *packed.entry(key).or_insert_with(|| {
                    let (id, k, n, ldb, c0) = key;
                    panels.push(w.panels(id, k, n, ldb, c0));
                    w.len() + panels.len() - 1
                })
            })
            .collect();
        op.set_packed(&ids);
    }
    let mut keep = Vec::new();
    for op in plans.iter().flat_map(|p| p.ops.iter()) {
        op.raw_weights(&mut keep);
    }
    let keep: HashSet<usize> = keep.into_iter().collect();
    let Weights { descs, blobs, loaded } = w;
    let mut out: Vec<Vec<f32>> = loaded.into_iter().zip(&descs).enumerate().map(|(i, (v, d))| if !keep.contains(&i) { Vec::new() } else { v.into_inner().unwrap_or_else(|| d.to_vec(blobs)) }).collect();
    out.extend(panels);
    out
}
