use std::path::Path;

use ndarray::Array2;
use tokenizers::Tokenizer;

use crate::types::{DecisionConfig, DecisionError};

pub const DEFAULT_CLS_ID: i64 = 50281;
pub const DEFAULT_SEP_ID: i64 = 50282;
pub const DEFAULT_PAD_ID: i64 = 50283;
pub const DEFAULT_MAX_LEN: usize = 7999;
pub const DEFAULT_TRUNC_HEAD: usize = 1024;

/// Tokenizes GLiDE prompts via `tokenizer.json` with middle truncation and left-padding.
pub struct GlideTokenizer {
    inner: Tokenizer,
    cls_id: i64,
    sep_id: i64,
    pad_id: i64,
    max_len: usize,
    trunc_head: usize,
}

impl GlideTokenizer {
    /// Load `tokenizer.json` with parameters from `decision_config.json`.
    pub fn from_file(path: &Path, config: Option<&DecisionConfig>) -> Result<Self, DecisionError> {
        if !path.is_file() {
            return Err(DecisionError::MissingModel(format!(
                "tokenizer file not found: {}",
                path.display()
            )));
        }
        let inner = Tokenizer::from_file(path).map_err(|err| {
            DecisionError::CorruptModel(format!(
                "failed to load tokenizer {}: {err}",
                path.display()
            ))
        })?;
        let cls_id = inner
            .token_to_id("[CLS]")
            .map(i64::from)
            .unwrap_or(DEFAULT_CLS_ID);
        let sep_id = inner
            .token_to_id("[SEP]")
            .map(i64::from)
            .unwrap_or(DEFAULT_SEP_ID);
        let pad_id = inner
            .token_to_id("[PAD]")
            .map(i64::from)
            .unwrap_or(DEFAULT_PAD_ID);
        let max_len = config.map(|c| c.max_len).unwrap_or(DEFAULT_MAX_LEN);
        let trunc_head = config.map(|c| c.trunc_head).unwrap_or(DEFAULT_TRUNC_HEAD);
        if max_len < 8 || trunc_head + 2 >= max_len {
            return Err(DecisionError::CorruptModel(format!(
                "invalid truncation bounds max_len={max_len} trunc_head={trunc_head}"
            )));
        }
        Ok(Self {
            inner,
            cls_id,
            sep_id,
            pad_id,
            max_len,
            trunc_head,
        })
    }

    /// Encode one prompt without special tokens, apply middle truncation, and wrap `[CLS] ... [SEP]`.
    pub fn encode_single(&self, text: &str) -> Result<Vec<i64>, DecisionError> {
        let encoding = self
            .inner
            .encode(text, false)
            .map_err(|err| DecisionError::Runtime(format!("tokenization failed: {err}")))?;
        let raw_ids = encoding.get_ids();
        Ok(truncate_and_wrap(
            raw_ids,
            self.max_len,
            self.trunc_head,
            self.cls_id,
            self.sep_id,
        ))
    }

    /// Encode a batch of prompts into left-padded `(input_ids, attention_mask)` tensors.
    pub fn encode_batch_left_padded(
        &self,
        texts: &[&str],
    ) -> Result<(Array2<i64>, Array2<i64>), DecisionError> {
        if texts.is_empty() {
            return Err(DecisionError::InvalidInput(
                "cannot encode empty batch".to_string(),
            ));
        }
        let mut seqs = Vec::with_capacity(texts.len());
        for text in texts {
            seqs.push(self.encode_single(text)?);
        }
        Ok(left_pad_sequences(&seqs, self.pad_id))
    }
}

/// Apply GLiDE middle truncation (`ids[..trunc_head] + tail`) and wrap with `[CLS]`/`[SEP]`.
pub fn truncate_and_wrap(
    raw_ids: &[u32],
    max_len: usize,
    trunc_head: usize,
    cls_id: i64,
    sep_id: i64,
) -> Vec<i64> {
    let budget = max_len.saturating_sub(2);
    let mut out = Vec::with_capacity(raw_ids.len().min(budget) + 2);
    out.push(cls_id);
    if raw_ids.len() > budget {
        let tail_len = budget.saturating_sub(trunc_head);
        for &id in &raw_ids[..trunc_head] {
            out.push(i64::from(id));
        }
        let tail_start = raw_ids.len() - tail_len;
        for &id in &raw_ids[tail_start..] {
            out.push(i64::from(id));
        }
    } else {
        for &id in raw_ids {
            out.push(i64::from(id));
        }
    }
    out.push(sep_id);
    out
}

/// Left-pad token sequences with `pad_id` and return `(input_ids, attention_mask)`.
pub fn left_pad_sequences(seqs: &[Vec<i64>], pad_id: i64) -> (Array2<i64>, Array2<i64>) {
    let batch = seqs.len();
    let max_seq = seqs.iter().map(|s| s.len()).max().unwrap_or(0);
    let mut ids = Array2::<i64>::from_elem((batch, max_seq), pad_id);
    let mut mask = Array2::<i64>::zeros((batch, max_seq));
    for (row, seq) in seqs.iter().enumerate() {
        let offset = max_seq - seq.len();
        for (col, &tok) in seq.iter().enumerate() {
            ids[[row, offset + col]] = tok;
            mask[[row, offset + col]] = 1;
        }
    }
    (ids, mask)
}
