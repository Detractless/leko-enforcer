//! The question for one verdict node, its probability read back, and the batched round runner.
//! Both website modes build every question here, so the prompts cannot drift apart.

use crate::scoring::{BatchAnswer, BatchQuestion, Scorer};
use crate::types::{ChoiceRequest, DecisionError, NoulRequest};
use crate::website_verdict::{node_threshold, round3, VerdictNode, VerdictTree};

/// The scorer question for `node` about the page `text`.
pub(crate) fn node_question(text: &str, node: &VerdictNode) -> BatchQuestion {
    match node {
        VerdictNode::Noul { instructions, .. } => BatchQuestion::Noul(NoulRequest {
            state: text.to_string(),
            instructions: (*instructions).to_string(),
            true_label: None,
            false_label: None,
        }),
        VerdictNode::Choice { instructions, criteria, .. } => BatchQuestion::Choice(ChoiceRequest {
            state: text.to_string(),
            instructions: (*instructions).to_string(),
            options: criteria.clone(),
        }),
    }
}

/// The node's probability: `noul` for a yes/no node, the target option for a choice node.
pub(crate) fn node_probability(node: &VerdictNode, answer: &BatchAnswer) -> Result<f64, DecisionError> {
    match (node, answer) {
        (VerdictNode::Noul { .. }, BatchAnswer::Noul(res)) => Ok(res.noul),
        (VerdictNode::Choice { target, .. }, BatchAnswer::Choice(res)) => {
            Ok(*res.probabilities.get(target).unwrap_or(&0.0))
        }
        _ => Err(DecisionError::Runtime("scorer answered a question of the other kind".to_string())),
    }
}

fn level(tree: &VerdictTree, depth: usize) -> &VerdictNode {
    [&tree.n1, &tree.n2, &tree.n3][depth]
}

/// Round 1 asks both roots in one `score_batch` call; each later round asks the next question of
/// every tree whose last answer reached its cut (`>=`). A tree that stops keeps 0 for the levels
/// it never asked, the same as `run_verdict_tree`. At most 3 rounds; an error in any round is
/// returned with no result.
pub(crate) fn run_trees_batched(
    scorer: &dyn Scorer,
    text: &str,
    trees: [&VerdictTree; 2],
) -> Result<[(bool, Vec<f64>); 2], DecisionError> {
    let mut probs = [[0.0_f64; 3]; 2];
    let mut going = [true, true];
    for depth in 0..3 {
        let asking: Vec<usize> = (0..2).filter(|&t| going[t]).collect();
        if asking.is_empty() {
            break;
        }
        let questions: Vec<BatchQuestion> =
            asking.iter().map(|&t| node_question(text, level(trees[t], depth))).collect();
        let answers = scorer.score_batch(&questions)?;
        if answers.len() != questions.len() {
            let msg = format!("scorer gave {} answers for {} questions", answers.len(), questions.len());
            return Err(DecisionError::Runtime(msg));
        }
        for (&t, answer) in asking.iter().zip(&answers) {
            let node = level(trees[t], depth);
            let p = node_probability(node, answer)?;
            probs[t][depth] = p;
            going[t] = p >= node_threshold(node);
        }
    }
    // A tree still going after level 3 reached all three cuts: it blocks.
    Ok([0, 1].map(|t| (going[t], probs[t].iter().map(|&p| round3(p)).collect())))
}
