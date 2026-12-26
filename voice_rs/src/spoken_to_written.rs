/// Convert spoken English number words and common units into written form.
pub fn normalize_written_text(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0usize;
    while i < tokens.len() {
        let low = tokens[i]
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_ascii_lowercase();
        if let Some(num) = word_number(&low) {
            if i + 1 < tokens.len() {
                let next_low = tokens[i + 1]
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_ascii_lowercase();
                if let Some(small) = word_number(&next_low) {
                    if num >= 20 && num % 10 == 0 && small < 10 {
                        out.push((num + small).to_string());
                        i += 2;
                        continue;
                    }
                }
            }
            out.push(num.to_string());
            i += 1;
            continue;
        }
        out.push(tokens[i].to_string());
        i += 1;
    }
    out.join(" ")
}

fn word_number(w: &str) -> Option<u32> {
    match w {
        "zero" => Some(0),
        "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        "eleven" => Some(11),
        "twelve" => Some(12),
        "thirteen" => Some(13),
        "fourteen" => Some(14),
        "fifteen" => Some(15),
        "sixteen" => Some(16),
        "seventeen" => Some(17),
        "eighteen" => Some(18),
        "nineteen" => Some(19),
        "twenty" => Some(20),
        "thirty" => Some(30),
        "forty" => Some(40),
        "fifty" => Some(50),
        "sixty" => Some(60),
        _ => None,
    }
}

/// True when `text` is nothing but one filler ("Yeah.", "Mm-hmm", "uh huh"): what Kroko makes
/// of near silence. The card mic does not type it when the turn held hardly any speech.
pub fn is_lone_filler(text: &str) -> bool {
    const FILLERS: [&str; 15] = ["um", "uh", "hm", "hmm", "mm", "mmm", "ah", "oh", "er", "huh", "yeah", "yep", "mhm", "mmhmm", "uhhuh"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    !words.is_empty() && words.len() <= 2 && FILLERS.contains(&words.concat().as_str())
}

#[cfg(test)]
mod tests {
    use super::is_lone_filler;

    #[test]
    fn a_lone_filler_is_told_from_real_words() {
        for filler in ["yeah", "Yeah.", "Mm-hmm.", "mhm", "uh huh", "Uh-huh!", "Hmm"] {
            assert!(is_lone_filler(filler), "{filler:?} is a lone filler");
        }
        for words in ["", "yeah that works", "open mail", "oh yeah", "no", "yes", "okay"] {
            assert!(!is_lone_filler(words), "{words:?} is not a lone filler");
        }
        println!("a lone filler is told from real words: ok");
    }
}
