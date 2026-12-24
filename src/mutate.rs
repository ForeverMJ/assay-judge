//! Single-point source mutations for Rust and C-like code.
//!
//! Works on tokens, not a full parse. Anything that does not compile is discarded later by the build
//! step, so the generator may over-produce but must never touch comments, strings or attributes.
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const FUNCTION: &str = r"\bfn\s+(\w+)";

/// A C function definition: a name at the start of a line, or after its return type there, then the
/// parameters and an opening brace (GNU style puts the return type on the line before).
pub const C_FUNCTION: &str = r"(?m)^(?:[A-Za-z_][\w \t\*]*[ \t\*])?([A-Za-z_]\w*)[ \t]*\([^;{]*\)\s*\{";

/// The function pattern for a source file, from its extension.
pub fn function_pattern_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("c" | "h" | "cc" | "cpp" | "cxx" | "hpp") => C_FUNCTION,
        _ => FUNCTION,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: &'static str,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// One edit. `start` and `end` are byte offsets into the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mutant {
    pub id: usize,
    pub operator: String,
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    pub line: usize,
    pub function: String,
}

impl Mutant {
    pub fn apply(&self, source: &str) -> String {
        format!("{}{}{}", &source[..self.start], self.replacement, &source[self.end..])
    }
}

const KINDS: [&str; 10] = ["space", "line", "block", "raw", "string", "char", "life", "num", "ident", "op"];

fn token_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?xs)\A(?:
    (?P<space>\s+)
  | (?P<line>//[^\n]*)
  | (?P<block>/\*)
  | (?P<raw>b?r(?P<hash>\#*)")
  | (?P<string>b?c?"(?:\\.|[^"\\])*")
  | (?P<char>b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[^}]*\}|.)|[^'\\])')
  | (?P<life>'[A-Za-z_]\w*)
  | (?P<num>0[xX][0-9a-fA-F_]+\w*|0b[01_]+\w*|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?\w*)
  | (?P<ident>[A-Za-z_]\w*)
  | (?P<op><<=|>>=|\.\.=|\.\.\.|<<|>>|->|=>|==|!=|<=|>=|&&|\|\||\+=|-=|\*=|/=|%=|&=|\|=|\^=|::|\.\.|[^\w\s])
)"#,
        )
        .unwrap()
    })
}

/// Code tokens; comments and whitespace are dropped.
pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let re = token_pattern();
    let (mut out, mut pos) = (Vec::new(), 0);
    while pos < source.len() {
        let caps = re.captures(&source[pos..]).ok_or_else(|| {
            let snippet: String = source[pos..].chars().take(20).collect();
            format!("cannot tokenize at offset {pos}: {snippet:?}")
        })?;
        let mut kind = *KINDS.iter().find(|k| caps.name(k).is_some()).unwrap();
        let mut end = pos + caps.get(0).unwrap().end();
        if kind == "block" {
            let mut depth = 1; // Rust block comments nest
            while depth > 0 {
                let rest = &source[end..];
                let (open, close) = (rest.find("/*"), rest.find("*/"));
                match (open, close) {
                    (Some(o), Some(c)) if o < c => {
                        depth += 1;
                        end += o + 2;
                    }
                    (_, Some(c)) => {
                        depth -= 1;
                        end += c + 2;
                    }
                    (Some(o), None) => {
                        depth += 1;
                        end += o + 2;
                    }
                    (None, None) => return Err("unterminated block comment".into()),
                }
            }
        } else if kind == "raw" {
            kind = "string";
            let close = format!("\"{}", &caps["hash"]);
            let at = source[end..].find(&close).ok_or("unterminated raw string")?;
            end += at + close.len();
        }
        if !matches!(kind, "space" | "line" | "block") {
            out.push(Token { kind, text: source[pos..end].to_string(), start: pos, end });
        }
        pos = end;
    }
    Ok(out)
}

/// Each opening bracket's index mapped to its closing index.
fn matching(tokens: &[Token]) -> HashMap<usize, usize> {
    let (mut pairs, mut stack) = (HashMap::new(), Vec::new());
    for (i, t) in tokens.iter().enumerate() {
        if t.kind == "op" && matches!(t.text.as_str(), "(" | "[" | "{") {
            stack.push(i);
        } else if t.kind == "op" && matches!(t.text.as_str(), ")" | "]" | "}") {
            if let Some(open) = stack.pop() {
                pairs.insert(open, i);
            }
        }
    }
    pairs
}

fn number(text: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^(0[xX][0-9a-fA-F_]+?|0b[01_]+|\d[\d_]*)((?:[iu](?:8|16|32|64|128|size))?)$").unwrap()
    });
    let Some(c) = re.captures(text) else { return vec![] };
    let (body, suffix) = (&c[1], &c[2]);
    let digits = body.replace('_', "");
    let prefix = body.get(..2).map(str::to_ascii_lowercase);
    let value = match prefix.as_deref() {
        Some("0x") => u128::from_str_radix(&digits[2..], 16),
        Some("0b") => u128::from_str_radix(&digits[2..], 2),
        _ => digits.parse::<u128>(),
    };
    let Ok(value) = value else { return vec![] };
    let mut values = vec![value.checked_add(1)];
    if value > 0 {
        values.push(Some(value - 1));
    }
    values
        .into_iter()
        .flatten()
        .map(|v| match prefix.as_deref() {
            Some("0x") => format!("{v:#x}{suffix}"),
            _ if body.starts_with("0b") => format!("{v:#b}{suffix}"),
            _ => format!("{v}{suffix}"),
        })
        .collect()
}

fn swap(op: &str) -> &'static [&'static str] {
    match op {
        "==" => &["!="],
        "!=" => &["=="],
        "<" => &["<="],
        "<=" => &["<"],
        ">" => &[">="],
        ">=" => &[">"],
        "+" => &["-"],
        "-" => &["+"],
        "*" => &["+"],
        "/" => &["*"],
        "%" => &["/"],
        "&" => &["|"],
        "|" => &["&"],
        "^" => &["|"],
        "<<" => &[">>"],
        ">>" => &["<<"],
        "&&" => &["||"],
        "||" => &["&&"],
        "+=" => &["-="],
        "-=" => &["+="],
        "|=" => &["&="],
        "&=" => &["|="],
        "^=" => &["|="],
        "<<=" => &[">>="],
        ">>=" => &["<<="],
        ".." => &["..="],
        "..=" => &[".."],
        _ => &[],
    }
}

/// These are only binary when something that yields a value comes before them.
const BINARY: [&str; 14] = ["+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "<", ">", "&&", "||"];

fn call(name: &str) -> Option<&'static str> {
    Some(match name {
        "wrapping_add" => "wrapping_sub",
        "wrapping_sub" => "wrapping_add",
        "saturating_add" => "wrapping_add",
        "saturating_sub" => "wrapping_sub",
        "min" => "max",
        "max" => "min",
        "true" => "false",
        "false" => "true",
        "to_le_bytes" => "to_be_bytes",
        "from_le_bytes" => "from_be_bytes",
        "from_le" => "from_be",
        "to_le" => "to_be",
        _ => return None,
    })
}

const KEYWORDS: [&str; 11] = ["return", "if", "in", "match", "while", "else", "let", "mut", "as", "case", "break"];
const DECLARATIONS: [&str; 24] = [
    "let", "const", "static", "use", "fn", "pub", "type", "struct", "extern", "impl", "mod", "enum", "unsafe",
    "macro_rules", "typedef", "return", "break", "continue", "if", "else", "for", "while", "match", "loop",
];
const MORE_DECLARATIONS: [&str; 2] = ["do", "switch"];

/// The line (counted from 1) holding byte `at`.
pub fn line_of(starts: &[usize], at: usize) -> usize {
    starts.partition_point(|&s| s <= at)
}

pub fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0).chain(source.match_indices('\n').map(|(i, _)| i + 1)).collect()
}

pub fn generate(source: &str, function_pattern: &str) -> Result<Vec<Mutant>, String> {
    let tokens = tokenize(source)?;
    let n = tokens.len();
    let text = |i: usize| tokens[i].text.as_str();
    let pairs = matching(&tokens);
    let pair = |i: usize| *pairs.get(&i).unwrap_or(&i);
    let mut skip: HashSet<usize> = HashSet::new();
    for (i, t) in tokens.iter().enumerate() {
        // attributes and C preprocessor lines
        if t.text == "#" {
            let j = i + 1 + usize::from(i + 1 < n && text(i + 1) == "!");
            if j < n && text(j) == "[" {
                skip.extend(i..=pair(j));
            } else {
                let stop = source[t.start..].find('\n').map(|s| s + t.start);
                let mut k = i;
                while k < n && stop.map_or(true, |s| tokens[k].start < s) {
                    skip.insert(k);
                    k += 1;
                }
            }
        }
    }
    let cfg_test = ["#", "[", "cfg", "(", "test", ")", "]"];
    for i in 0..n.saturating_sub(6) {
        // Rust items under #[cfg(test)] are the tests, not the code
        if (0..7).all(|k| text(i + k) == cfg_test[k]) {
            let mut j = i + 7;
            while j < n && !matches!(text(j), "{" | ";") {
                j = if matches!(text(j), "(" | "[") { pair(j) + 1 } else { j + 1 };
            }
            if j < n {
                skip.extend(i..=if text(j) == "{" { pair(j) } else { j });
            }
        }
    }
    let lines = line_starts(source);
    let marks: Vec<(usize, String)> = Regex::new(function_pattern)
        .map_err(|e| format!("bad function_pattern: {e}"))?
        .captures_iter(source)
        .map(|c| {
            let name = c.iter().skip(1).flatten().find(|g| !g.as_str().is_empty()).or(c.get(0)).unwrap();
            (c.get(0).unwrap().start(), name.as_str().to_string())
        })
        // `else if (x) {` at the start of a line looks like a definition
        .filter(|(_, name)| !matches!(name.as_str(), "if" | "while" | "for" | "switch" | "return" | "sizeof" | "do" | "else"))
        .collect();
    let mut found: Vec<Mutant> = Vec::new();
    let mut add = |operator: &str, start: usize, end: usize, replacement: String| {
        let k = marks.partition_point(|(s, _)| *s <= start);
        found.push(Mutant {
            id: found.len(),
            operator: operator.into(),
            start,
            end,
            replacement,
            line: line_of(&lines, start),
            function: if k > 0 { marks[k - 1].1.clone() } else { "<top>".into() },
        });
    };

    for (i, t) in tokens.iter().enumerate() {
        if skip.contains(&i) {
            continue;
        }
        let value = i > 0 && {
            let b = &tokens[i - 1];
            matches!(b.kind, "num" | "char" | "string")
                || matches!(b.text.as_str(), ")" | "]")
                || b.kind == "ident" && !KEYWORDS.contains(&b.text.as_str())
        };
        let swaps = swap(&t.text);
        if t.kind == "op" && !swaps.is_empty() && (!BINARY.contains(&t.text.as_str()) || value) {
            for r in swaps {
                add("operator", t.start, t.end, r.to_string());
            }
        } else if t.kind == "num" {
            for r in number(&t.text) {
                add("constant", t.start, t.end, r);
            }
        } else if let (true, Some(r)) = (t.kind == "ident", call(&t.text)) {
            add("call", t.start, t.end, r.into());
        } else if matches!(t.text.as_str(), "if" | "while") && i + 1 < n && text(i + 1) != "let" {
            let mut j = i + 1;
            while j < n && !matches!(text(j), "{" | ";") {
                j = pair(j) + 1;
                let c_head = source[t.start..].starts_with("if (") || source[t.start..].starts_with("while (");
                if text(i + 1) == "(" && c_head && j < n
                    && !matches!(text(j), "&&" | "||" | "==" | "!=" | "<" | ">" | "<=" | ">=" | ".")
                {
                    break;
                }
            }
            if j < n {
                let (a, b) = (tokens[i + 1].start, tokens[j - 1].end);
                let c_style = source[a..].starts_with('(') && pairs.get(&(i + 1)) == Some(&(j - 1));
                let cond = source.get(a..b).unwrap_or(""); // Python slicing: empty when b < a
                add("negate", a, b, if c_style { format!("(!{cond})") } else { format!("!({cond})") });
            }
        }
    }

    let mut begin = 0; // delete whole assignment / call statements
    for (i, t) in tokens.iter().enumerate() {
        if matches!(t.text.as_str(), "{" | "}") {
            begin = i + 1;
        } else if t.text == ";" && t.kind == "op" {
            let body = &tokens[begin..i];
            if !body.is_empty()
                && !(begin..i).any(|k| skip.contains(&k))
                && !DECLARATIONS.contains(&body[0].text.as_str())
                && !MORE_DECLARATIONS.contains(&body[0].text.as_str())
                && (body.iter().any(|b| b.text.ends_with('=') && !matches!(b.text.as_str(), "==" | "!=" | "<=" | ">="))
                    || body[body.len() - 1].text == ")")
            {
                add("delete", body[0].start, t.end, String::new());
            }
            begin = i + 1;
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(text: &str) -> Vec<String> {
        generate(text, FUNCTION).unwrap().iter().map(|m| m.apply(text)).collect()
    }

    #[test]
    fn leaves_comments_strings_and_attributes_alone() {
        let text = "#[repr(align(4))] /* 1 /* 2 */ < */ fn f() { g(\"a<b 1\"); } // 3 == 4\nconst R: &str = r#\"5 \" 6\"#;";
        let out = changes(text);
        assert!(!out.is_empty());
        for o in out {
            for kept in ["#[repr(align(4))]", "/* 1 /* 2 */ < */", "// 3 == 4", "r#\"5 \" 6\"#"] {
                assert!(o.contains(kept), "{kept} lost in {o}");
            }
        }
    }

    #[test]
    fn lifetime_is_not_a_char() {
        let kinds: Vec<_> = tokenize("'a 'x' b'\\n'").unwrap().iter().map(|t| t.kind).collect();
        assert_eq!(kinds, ["life", "char", "char"]);
    }

    #[test]
    fn deref_and_reference_are_not_binary() {
        assert!(generate("fn f() { g(*p, &q) }", FUNCTION).unwrap().is_empty());
    }

    #[test]
    fn boundary_constant_and_deletion() {
        let out = changes("fn f() { if a < 4 { *p = b; } }");
        for want in ["a <= 4", "a < 5", "a < 3", "!(a < 4)", "{  }"] {
            assert!(out.iter().any(|o| o.contains(want)), "{want}");
        }
    }

    #[test]
    fn c_function_attribution() {
        let src = "static int\nclamp (int x)\n{\n    if (x < 0) {\n        return 0;\n    }\n    return x + 1;\n}\n\n\
                   int *twice(const int *p, void (*cb)(int)) {\n    return p + 2;\n}\nint proto(int y);\n";
        let ms = generate(src, C_FUNCTION).unwrap();
        let names: HashSet<_> = ms.iter().map(|m| m.function.as_str()).collect();
        assert_eq!(names, HashSet::from(["clamp", "twice"]));
        assert_eq!(function_pattern_for(std::path::Path::new("x/m.c")), C_FUNCTION);
        assert_eq!(function_pattern_for(std::path::Path::new("lib.rs")), FUNCTION);
    }

    #[test]
    fn function_attribution() {
        let ms = generate("fn a() { x + 1 } fn b() { y - 1 }", FUNCTION).unwrap();
        let names: HashSet<_> = ms.iter().map(|m| m.function.as_str()).collect();
        assert_eq!(names, HashSet::from(["a", "b"]));
    }

    #[test]
    fn cfg_test_module_is_not_mutated() {
        let src = "fn f(a: i32) -> i32 { a + 1 }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert_eq!(super::f(1), 2); }\n}\n";
        let lines: HashSet<_> = generate(src, FUNCTION).unwrap().iter().map(|m| m.line).collect();
        assert_eq!(lines, HashSet::from([1]));
    }

    #[test]
    fn number_formats() {
        assert_eq!(number("0x1F_u8"), ["0x20u8", "0x1eu8"]);
        assert_eq!(number("0b10"), ["0b11", "0b1"]);
        assert_eq!(number("0"), ["1"]);
        assert_eq!(number("1.5"), Vec::<String>::new());
        assert_eq!(number("10usize"), ["11usize", "9usize"]);
    }
}
