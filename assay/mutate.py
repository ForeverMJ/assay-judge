"""Generate single-point source mutations for Rust and C-like code.

Works on tokens, not a full parse. Anything that does not compile is discarded
later by the build step, so the generator may over-produce but must never touch
comments, strings or attributes.
"""
import re
from bisect import bisect_right
from dataclasses import dataclass

TOKEN = re.compile(r"""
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
""", re.X | re.S)

SWAP = {
    "==": ["!="], "!=": ["=="], "<": ["<="], "<=": ["<"], ">": [">="], ">=": [">"],
    "+": ["-"], "-": ["+"], "*": ["+"], "/": ["*"], "%": ["/"],
    "&": ["|"], "|": ["&"], "^": ["|"], "<<": [">>"], ">>": ["<<"],
    "&&": ["||"], "||": ["&&"], "+=": ["-="], "-=": ["+="], "|=": ["&="], "&=": ["|="],
    "^=": ["|="], "<<=": [">>="], ">>=": ["<<="], "..": ["..="], "..=": [".."],
}
# These are only binary when something that yields a value comes before them.
BINARY = set("+ - * / % & | ^ << >> < > && ||".split())
CALLS = {
    "wrapping_add": "wrapping_sub", "wrapping_sub": "wrapping_add",
    "saturating_add": "wrapping_add", "saturating_sub": "wrapping_sub",
    "min": "max", "max": "min", "is_null": None, "true": "false", "false": "true",
    "to_le_bytes": "to_be_bytes", "from_le_bytes": "from_be_bytes",
    "from_le": "from_be", "to_le": "to_be",
}
KEYWORDS = {"return", "if", "in", "match", "while", "else", "let", "mut", "as", "case", "break"}
DECLARATIONS = {"let", "const", "static", "use", "fn", "pub", "type", "struct", "extern", "impl",
                "mod", "enum", "unsafe", "macro_rules", "typedef", "return", "break", "continue",
                "if", "else", "for", "while", "match", "loop", "do", "switch"}
FUNCTION = r"\bfn\s+(\w+)"


@dataclass(frozen=True)
class Token:
    kind: str
    text: str
    start: int
    end: int


@dataclass(frozen=True)
class Mutant:
    id: int
    operator: str
    start: int
    end: int
    replacement: str
    line: int
    function: str

    def apply(self, source):
        return source[:self.start] + self.replacement + source[self.end:]


def tokenize(source):
    """Return code tokens; comments and whitespace are dropped."""
    out, pos = [], 0
    while pos < len(source):
        m = TOKEN.match(source, pos)
        if not m:
            raise ValueError(f"cannot tokenize at offset {pos}: {source[pos:pos+20]!r}")
        kind, end = m.lastgroup, m.end()
        if m.group("block"):
            kind, depth = "block", 1
            while depth:                      # Rust block comments nest
                n = re.compile(r"/\*|\*/").search(source, end)
                if not n:
                    raise ValueError("unterminated block comment")
                depth += 1 if n.group() == "/*" else -1
                end = n.end()
        elif m.group("raw"):
            kind, close = "string", '"' + m.group("hash")
            end = source.index(close, end) + len(close)
        if kind not in ("space", "line", "block"):
            out.append(Token(kind, source[pos:end], pos, end))
        pos = end
    return out


def _matching(tokens):
    """Map each opening bracket index to its closing index."""
    pairs, stack = {}, []
    for i, t in enumerate(tokens):
        if t.kind == "op" and t.text in "([{":
            stack.append(i)
        elif t.kind == "op" and t.text in ")]}" and stack:
            pairs[stack.pop()] = i
    return pairs


def _number(text):
    m = re.fullmatch(r"(0[xX][0-9a-fA-F_]+?|0b[01_]+|\d[\d_]*)((?:[iu](?:8|16|32|64|128|size))?)", text)
    if not m:
        return []
    body, suffix = m.groups()
    value = int(body.replace("_", ""), 0) if body[:2].lower() in ("0x", "0b") else int(body.replace("_", ""))
    fmt = hex if body[:2].lower() == "0x" else bin if body[:2] == "0b" else str
    return [fmt(v) + suffix for v in ([value + 1] + ([value - 1] if value else []))]


def generate(source, function_pattern=FUNCTION):
    tokens = tokenize(source)
    pairs = _matching(tokens)
    skip = set()
    for i, t in enumerate(tokens):            # attributes and C preprocessor lines
        if t.text == "#":
            j = i + 1 + (i + 1 < len(tokens) and tokens[i + 1].text == "!")
            if j < len(tokens) and tokens[j].text == "[":
                skip.update(range(i, pairs.get(j, j) + 1))
            else:
                stop = source.find("\n", t.start)
                k = i
                while k < len(tokens) and (stop < 0 or tokens[k].start < stop):
                    skip.add(k)
                    k += 1
    for i in range(len(tokens) - 6):          # Rust items under #[cfg(test)] are the tests, not the code
        if [t.text for t in tokens[i:i + 7]] == ["#", "[", "cfg", "(", "test", ")", "]"]:
            j = i + 7
            while j < len(tokens) and tokens[j].text not in ("{", ";"):
                j = pairs.get(j, j) + 1 if tokens[j].text in "([" else j + 1
            if j < len(tokens):
                skip.update(range(i, (pairs.get(j, j) if tokens[j].text == "{" else j) + 1))
    lines = [0] + [m.end() for m in re.finditer("\n", source)]
    marks = [(m.start(), next(g for g in m.groups() if g)) for m in re.finditer(function_pattern, source)]
    starts = [m[0] for m in marks]
    found = []

    def add(operator, start, end, text):
        n = bisect_right(starts, start)
        found.append(Mutant(len(found), operator, start, end, text,
                            bisect_right(lines, start), marks[n - 1][1] if n else "<top>"))

    for i, t in enumerate(tokens):
        if i in skip:
            continue
        before = tokens[i - 1] if i else None
        value = before is not None and (before.kind in ("num", "char", "string") or before.text in (")", "]") or
                                        before.kind == "ident" and before.text not in KEYWORDS)
        if t.kind == "op" and t.text in SWAP and (t.text not in BINARY or value):
            for r in SWAP[t.text]:
                add("operator", t.start, t.end, r)
        elif t.kind == "num":
            for r in _number(t.text):
                add("constant", t.start, t.end, r)
        elif t.kind == "ident" and CALLS.get(t.text):
            add("call", t.start, t.end, CALLS[t.text])
        elif t.text in ("if", "while") and i + 1 < len(tokens) and tokens[i + 1].text != "let":
            j = i + 1
            while j < len(tokens) and tokens[j].text not in ("{", ";"):
                j = pairs.get(j, j) + 1
                if tokens[i + 1].text == "(" and source[t.start:].startswith(("if (", "while (")) and j < len(tokens) \
                        and tokens[j].text not in ("&&", "||", "==", "!=", "<", ">", "<=", ">=", "."):
                    break
            if j < len(tokens):
                a, b = tokens[i + 1].start, tokens[j - 1].end
                c_style = source[a] == "(" and pairs.get(i + 1) == j - 1
                add("negate", a, b, f"(!{source[a:b]})" if c_style else f"!({source[a:b]})")

    begin = 0                                 # delete whole assignment / call statements
    for i, t in enumerate(tokens):
        if t.text in ("{", "}"):
            begin = i + 1
        elif t.text == ";" and t.kind == "op":
            body = tokens[begin:i]
            if body and not skip & set(range(begin, i)) and body[0].text not in DECLARATIONS and (
                    any(b.text.endswith("=") and b.text not in ("==", "!=", "<=", ">=") for b in body)
                    or body[-1].text == ")"):
                add("delete", body[0].start, t.end, "")
            begin = i + 1
    return found
