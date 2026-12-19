"""Single-point mutations for Python sources, located with CPython's own parser.

Embedded in the assay binary and run with the Python that the audited code uses:
    python3 -I -c SCRIPT generate      source on stdin; prints the mutants as JSON (UTF-8 byte offsets)
    python3 -I -c SCRIPT normalize SOURCE OUTPUT
"""
import ast
import json
import sys
from bisect import bisect_right

COMPARE = {ast.Eq: "!=", ast.NotEq: "==", ast.Lt: "<=", ast.LtE: "<", ast.Gt: ">=", ast.GtE: ">",
           ast.Is: "is not", ast.IsNot: "is", ast.In: "not in", ast.NotIn: "in"}
BINARY = {ast.Add: "-", ast.Sub: "+", ast.Mult: "+", ast.Div: "*", ast.FloorDiv: "*", ast.Mod: "//",
          ast.BitAnd: "|", ast.BitOr: "&", ast.BitXor: "|", ast.LShift: ">>", ast.RShift: "<<", ast.Pow: "*"}
CALLS = {"min": "max", "max": "min", "any": "all", "all": "any"}


def generate(source):
    tree = ast.parse(source)
    raw = source.encode()
    starts = [0]
    for line in raw.splitlines(keepends=True):
        starts.append(starts[-1] + len(line))
    found = []

    def place(line, column):                  # ast columns count UTF-8 bytes
        return len(raw[:starts[line - 1] + column].decode())

    def span(node):
        return place(node.lineno, node.col_offset), place(node.end_lineno, node.end_col_offset)

    lines = [0]
    for line in source.splitlines(keepends=True):
        lines.append(lines[-1] + len(line))

    def add(operator, start, end, text, function):
        if source[start:end] != text:
            found.append((start, end, operator, text, function))

    def between(left, right, text, operator, function):
        """Replace the operator between two operands, keeping brackets that surround them."""
        a, b = span(left)[1], span(right)[0]
        gap = source[a:b]
        if "#" in gap or "\\" in gap:
            return
        inner = gap.lstrip(") \t\r\n")
        begin = a + len(gap) - len(inner)
        add(operator, begin, begin + len(inner.rstrip("( \t\r\n")), text, function)

    def visit(node, function):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            function = node.name
        if isinstance(node, (ast.JoinedStr, ast.arguments)) or type(node).__name__ == "TemplateStr":
            return                            # positions inside f-strings are unreliable before 3.12
        if isinstance(node, ast.Compare):
            for left, op, right in zip([node.left, *node.comparators], node.ops, node.comparators):
                between(left, right, COMPARE[type(op)], "operator", function)
        elif isinstance(node, ast.BinOp) and type(node.op) in BINARY:
            between(node.left, node.right, BINARY[type(node.op)], "operator", function)
        elif isinstance(node, ast.BoolOp):
            for left, right in zip(node.values, node.values[1:]):
                between(left, right, "or" if isinstance(node.op, ast.And) else "and", "operator", function)
        elif isinstance(node, ast.AugAssign) and type(node.op) in BINARY:
            between(node.target, node.value, BINARY[type(node.op)] + "=", "operator", function)
        elif isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            a, b = span(node)
            add("negate", a, b, f"bool({source[slice(*span(node.operand))]})", function)
        elif isinstance(node, ast.Constant):
            a, b = span(node)
            if isinstance(node.value, bool):
                add("constant", a, b, str(not node.value), function)
            elif isinstance(node.value, int):
                for v in [node.value + 1] + ([node.value - 1] if node.value else []):
                    add("constant", a, b, str(v), function)
        elif isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id in CALLS:
            add("call", *span(node.func), CALLS[node.func.id], function)
        if isinstance(node, (ast.If, ast.While, ast.IfExp)):
            a, b = span(node.test)
            add("negate", a, b, f"(not ({source[a:b]}))", function)
        if isinstance(node, ast.comprehension):
            for test in node.ifs:
                a, b = span(test)
                add("negate", a, b, f"(not ({source[a:b]}))", function)
        if isinstance(node, (ast.Assign, ast.AugAssign)) or isinstance(node, ast.Expr) and isinstance(
                node.value, (ast.Call, ast.Await)):
            add("delete", *span(node), "pass", function)
        for child in ast.iter_child_nodes(node):
            visit(child, function)

    visit(tree, "<top>")
    nbytes = lambda i: len(source[:i].encode())
    return [dict(operator=operator, start=nbytes(start), end=nbytes(end), replacement=text,
                 line=bisect_right(lines, start), function=function)
            for start, end, operator, text, function in sorted(set(found))]


def normalize(source):
    """Bytes that are equal when two sources compile to the same code, ignoring line numbers."""
    def strip(code):
        return (code.co_name, code.co_code, code.co_names, code.co_varnames, code.co_freevars, code.co_cellvars,
                code.co_argcount, code.co_posonlyargcount, code.co_kwonlyargcount, code.co_flags,
                getattr(code, "co_exceptiontable", b""),
                tuple(strip(c) if hasattr(c, "co_code") else (type(c).__name__, repr(c)) for c in code.co_consts))
    return repr(strip(compile(source, "source", "exec", dont_inherit=True))).encode()


if sys.argv[1] == "generate":
    json.dump(generate(sys.stdin.buffer.read().decode()), sys.stdout, ensure_ascii=False)
elif sys.argv[1] == "normalize":
    with open(sys.argv[2], encoding="utf-8") as f:
        text = f.read()
    with open(sys.argv[3], "wb") as f:
        f.write(normalize(text))
