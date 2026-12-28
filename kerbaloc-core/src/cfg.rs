use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub values: Vec<(String, String)>,
    pub children: Vec<Node>,
}

/// Compatibility diagnostics for game-owned input, never permission to accept
/// malformed generated translation packs. `line` is a one-based source line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceWarning {
    UnclosedNode { line: usize, name: String },
    UnexpectedClosingBrace { line: usize },
    IgnoredToken { line: usize, token: String },
}

impl std::fmt::Display for SourceWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnclosedNode { line, name } => write!(
                f,
                "줄 {line}: 닫히지 않은 '{name}' 노드 — KSP처럼 파일 끝까지 읽은 내용을 보존했습니다"
            ),
            Self::UnexpectedClosingBrace { line } => write!(
                f,
                "줄 {line}: 최상위의 여분 닫는 중괄호 — KSP처럼 이후 내용을 읽지 않았습니다"
            ),
            Self::IgnoredToken { line, token } => write!(
                f,
                "줄 {line}: 값이나 노드 이름으로 쓰이지 않는 토큰 '{token}'을 건너뛰었습니다"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceParse {
    pub root: Node,
    pub warnings: Vec<SourceWarning>,
}

enum SourceToken<'a> {
    Open,
    Close,
    Value(&'a str, &'a str),
    Bare(&'a str),
}

fn source_line<'a>(raw: &'a str, line: usize, out: &mut Vec<(usize, SourceToken<'a>)>) {
    // ConfigNode separates braces before interpreting the first '='. Quotes
    // do not escape comments or braces in this format.
    let raw = strip_comment(raw);
    let mut start = 0;
    fn value<'a>(part: &'a str, line: usize, out: &mut Vec<(usize, SourceToken<'a>)>) {
        let part = part.trim();
        if !part.is_empty() {
            let token = match part.split_once('=') {
                Some((key, value)) => SourceToken::Value(key.trim(), value.trim()),
                None => SourceToken::Bare(part),
            };
            out.push((line, token));
        }
    }
    // Flush each piece separately so a value cannot consume a structural brace.
    for (offset, ch) in raw.char_indices() {
        if matches!(ch, '{' | '}') {
            value(&raw[start..offset], line, out);
            start = offset + 1;
            out.push((
                line,
                if ch == '{' {
                    SourceToken::Open
                } else {
                    SourceToken::Close
                },
            ));
        }
    }
    value(&raw[start..], line, out);
}

/// Read a source CFG using KSP ConfigNode's tolerant input semantics.
///
/// EOF preserves open nodes; an unmatched top-level '}' ends the input; a bare
/// name only names an immediately following '{'. The original file is never
/// rewritten. Call [`parse`] to validate generated/installed translation CFGs.
pub fn parse_source(text: &str) -> SourceParse {
    // KSP's file reader consumes the UTF-8 BOM before ConfigNode sees the text.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut tokens = Vec::new();
    let (mut start, mut line, mut after_cr) = (0, 1, false);
    for (offset, ch) in text.char_indices() {
        if ch == '\n' && after_cr {
            start = offset + 1;
            after_cr = false;
            continue;
        }
        after_cr = ch == '\r';
        if matches!(ch, '\n' | '\r') {
            source_line(&text[start..offset], line, &mut tokens);
            start = offset + 1;
            line += 1;
        }
    }
    source_line(&text[start..], line, &mut tokens);

    let empty = |name: String| Node {
        name,
        values: vec![],
        children: vec![],
    };
    let mut nodes = vec![(0, empty(String::new()))];
    let mut warnings = Vec::new();
    let mut index = 0;
    while let Some((line, token)) = tokens.get(index) {
        match token {
            SourceToken::Value(key, value) => {
                nodes
                    .last_mut()
                    .unwrap()
                    .1
                    .values
                    .push((key.to_string(), value.to_string()));
            }
            SourceToken::Open => nodes.push((*line, empty(String::new()))),
            SourceToken::Close => {
                if nodes.len() == 1 {
                    warnings.push(SourceWarning::UnexpectedClosingBrace { line: *line });
                    break;
                }
                let (_, node) = nodes.pop().unwrap();
                nodes.last_mut().unwrap().1.children.push(node);
            }
            SourceToken::Bare(name) => {
                if matches!(tokens.get(index + 1), Some((_, SourceToken::Open))) {
                    let opening_line = tokens[index + 1].0;
                    nodes.push((opening_line, empty(name.to_string())));
                    index += 1;
                } else {
                    warnings.push(SourceWarning::IgnoredToken {
                        line: *line,
                        token: name.to_string(),
                    });
                }
            }
        }
        index += 1;
    }
    while nodes.len() > 1 {
        let (line, node) = nodes.pop().unwrap();
        warnings.push(SourceWarning::UnclosedNode {
            line,
            name: node.name.clone(),
        });
        nodes.last_mut().unwrap().1.children.push(node);
    }
    SourceParse {
        root: nodes.pop().unwrap().1,
        warnings,
    }
}

#[derive(Debug, Error)]
pub enum CfgError {
    #[error("중괄호 불균형 (줄 {line})")]
    UnbalancedBraces { line: usize },
}

fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(i) => &line[..i],
        None => line,
    }
}

pub fn parse(text: &str) -> Result<Node, CfgError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut nodes: Vec<Node> = vec![Node {
        name: String::new(),
        values: vec![],
        children: vec![],
    }];
    let mut pending_name: Option<String> = None;

    for (lineno, raw) in text.lines().enumerate() {
        let mut rest = strip_comment(raw).trim();
        while !rest.is_empty() {
            let eq = rest.find('=');
            let brace = rest.find(['{', '}']);
            if let Some(e) = eq {
                if brace.is_none_or(|b| e < b) {
                    // 값 줄: 첫 '=' 기준 분리. 중괄호는 값 안에서도 구조 문자이므로
                    // 값은 다음 중괄호 직전까지만 취하고 나머지는 계속 처리한다.
                    let name = rest[..e].trim().to_string();
                    let end = brace.unwrap_or(rest.len());
                    let value = rest[e + 1..end].trim().to_string();
                    nodes.last_mut().unwrap().values.push((name, value));
                    rest = rest[end..].trim();
                    continue;
                }
            }
            if let Some(b) = brace {
                let before = rest[..b].trim();
                if !before.is_empty() {
                    pending_name = Some(before.to_string());
                }
                if rest.as_bytes()[b] == b'{' {
                    let name = pending_name.take().unwrap_or_default();
                    nodes.push(Node {
                        name,
                        values: vec![],
                        children: vec![],
                    });
                } else {
                    if nodes.len() < 2 {
                        return Err(CfgError::UnbalancedBraces { line: lineno + 1 });
                    }
                    let done = nodes.pop().unwrap();
                    nodes.last_mut().unwrap().children.push(done);
                }
                rest = rest[b + 1..].trim();
            } else {
                // 중괄호도 '='도 없는 토큰 = 다음 '{'의 노드 이름
                pending_name = Some(rest.to_string());
                rest = "";
            }
        }
    }
    if nodes.len() != 1 {
        return Err(CfgError::UnbalancedBraces {
            line: text.lines().count(),
        });
    }
    Ok(nodes.pop().unwrap())
}

fn write_node(out: &mut String, node: &Node, depth: usize) {
    let tab = "\t".repeat(depth);
    out.push_str(&format!("{tab}{}\n{tab}{{\n", node.name));
    for (k, v) in &node.values {
        out.push_str(&format!("{tab}\t{k} = {v}\n"));
    }
    for c in &node.children {
        write_node(out, c, depth + 1);
    }
    out.push_str(&format!("{tab}}}\n"));
}

pub fn serialize(root: &Node) -> String {
    let mut out = String::new();
    for (k, v) in &root.values {
        out.push_str(&format!("{k} = {v}\n"));
    }
    for c in &root.children {
        write_node(&mut out, c, 0);
    }
    out
}

pub fn roundtrip_ok(text: &str) -> Result<bool, CfgError> {
    let a = parse(text)?;
    let b = parse(&serialize(&a))?;
    Ok(a == b)
}
