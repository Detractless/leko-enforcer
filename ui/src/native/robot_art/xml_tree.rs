//! A small XML reader for the robot svg: elements, quoted attributes, text, comments. It also
//! reads the CSS the svg carries (custom properties on the root and `#id { fill: ... }` rules).
//! No crate is used; malformed text returns an error string and never panics.

use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Default)]
pub struct Node {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Rc<Node>>,
    pub text: String,
}

impl Node {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn id(&self) -> Option<&str> { self.attr("id") }

    /// The reference in `xlink:href` or `href`, without the leading `#`.
    pub fn href(&self) -> Option<&str> {
        self.attr("xlink:href").or_else(|| self.attr("href")).and_then(|v| v.strip_prefix('#'))
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn is_space(c: u8) -> bool { c == b' ' || c == b'\n' || c == b'\t' || c == b'\r' }

/// Reads one start tag at `i` (just after `<`). Returns the node, the next index and whether it self-closes.
fn start_tag(src: &str, mut i: usize) -> Result<(Node, usize, bool), String> {
    let b = src.as_bytes();
    let name_end = (i..b.len()).find(|&j| is_space(b[j]) || b[j] == b'>' || b[j] == b'/').ok_or("unterminated tag")?;
    let mut node = Node { tag: src[i..name_end].to_string(), ..Default::default() };
    if node.tag.is_empty() { return Err("empty tag name".into()); }
    i = name_end;
    loop {
        while i < b.len() && is_space(b[i]) { i += 1; }
        match b.get(i) {
            None => return Err(format!("unterminated tag <{}>", node.tag)),
            Some(b'>') => return Ok((node, i + 1, false)),
            Some(b'/') => {
                if b.get(i + 1) == Some(&b'>') { return Ok((node, i + 2, true)); }
                return Err(format!("stray slash in <{}>", node.tag));
            }
            _ => {}
        }
        let key_end = (i..b.len()).find(|&j| b[j] == b'=' || is_space(b[j]) || b[j] == b'>' || b[j] == b'/').ok_or("unterminated attribute")?;
        let key = src[i..key_end].to_string();
        i = key_end;
        while i < b.len() && is_space(b[i]) { i += 1; }
        if b.get(i) != Some(&b'=') { return Err(format!("attribute `{key}` has no value in <{}>", node.tag)); }
        i += 1;
        while i < b.len() && is_space(b[i]) { i += 1; }
        let quote = *b.get(i).ok_or("unterminated attribute")?;
        if quote != b'"' && quote != b'\'' { return Err(format!("attribute `{key}` is not quoted")); }
        let end = (i + 1..b.len()).find(|&j| b[j] == quote).ok_or_else(|| format!("attribute `{key}` has no closing quote"))?;
        node.attrs.push((key, unescape(&src[i + 1..end])));
        i = end + 1;
    }
}

pub fn parse(src: &str) -> Result<Rc<Node>, String> {
    let b = src.as_bytes();
    let mut stack: Vec<Node> = Vec::new();
    let mut root: Option<Rc<Node>> = None;
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let end = src[i..].find('<').map_or(b.len(), |p| i + p);
            if let Some(top) = stack.last_mut() { top.text.push_str(&unescape(&src[i..end])); }
            i = end;
            continue;
        }
        let rest = &src[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").ok_or("unterminated comment")? + 3;
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            i += rest.find('>').ok_or("unterminated declaration")? + 1;
        } else if rest.starts_with("</") {
            let end = rest.find('>').ok_or("unterminated closing tag")?;
            let name = rest[2..end].trim();
            let node = stack.pop().ok_or_else(|| format!("closing </{name}> with nothing open"))?;
            if node.tag != name { return Err(format!("<{}> is closed by </{name}>", node.tag)); }
            i += end + 1;
            match stack.last_mut() {
                Some(parent) => parent.children.push(Rc::new(node)),
                None => root = Some(Rc::new(node)),
            }
        } else {
            let (node, next, closed) = start_tag(src, i + 1)?;
            i = next;
            if closed {
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Rc::new(node)),
                    None => root = Some(Rc::new(node)),
                }
            } else {
                stack.push(node);
            }
        }
    }
    if let Some(open) = stack.last() { return Err(format!("<{}> is never closed", open.tag)); }
    root.ok_or_else(|| "the svg has no root element".to_string())
}

/// The CSS in the svg: custom properties from the root `style` attribute and rules from `<style>`.
#[derive(Debug, Default)]
pub struct Styles {
    /// `--name` (without the dashes) to its value text.
    pub vars: HashMap<String, String>,
    /// Element id to its declarations, from rules such as `#robot #head-shell { fill: var(--head-shell); }`.
    pub rules: HashMap<String, HashMap<String, String>>,
}

fn declarations(text: &str) -> Vec<(String, String)> {
    text.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

pub fn read_styles(root: &Node) -> Styles {
    let mut styles = Styles::default();
    if let Some(style) = root.attr("style") {
        for (k, v) in declarations(style) {
            if let Some(name) = k.strip_prefix("--") { styles.vars.insert(name.to_string(), v); }
        }
    }
    fn walk(node: &Node, styles: &mut Styles) {
        if node.tag == "style" {
            for rule in node.text.split('}') {
                let Some((selector, body)) = rule.split_once('{') else { continue };
                let Some(id) = selector.split_whitespace().last().and_then(|s| s.strip_prefix('#')) else { continue };
                let entry = styles.rules.entry(id.to_string()).or_default();
                for (k, v) in declarations(body) { entry.insert(k, v); }
            }
        }
        for child in &node.children { walk(child, styles); }
    }
    walk(root, &mut styles);
    styles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_elements_attributes_and_style_rules() {
        let doc = "<svg style=\"--a: #fff; --b: #000;\"><style>#x #g1 { fill: var(--a); }</style><g id='g1'><path d=\"M0 0\n L1 1\"/></g></svg>";
        let root = parse(doc).unwrap();
        let styles = read_styles(&root);
        assert_eq!(styles.vars["a"], "#fff");
        assert_eq!(styles.rules["g1"]["fill"], "var(--a)");
        assert_eq!(root.children[1].children[0].attr("d"), Some("M0 0\n L1 1"));
    }

    #[test]
    fn broken_text_is_an_error_not_a_panic() {
        for bad in ["", "<svg><g></svg>", "<svg a=1/>", "<svg", "<svg a=\"x/>", "</svg>"] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
