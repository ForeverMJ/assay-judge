"""Runs the real program and changes one thing a judge could observe.

Installed by `assay check` next to a shell stand-in named after the program:
    probe.py MODE BIN_DIR ARGV0 ARGS...
The real program lives in BIN_DIR/.assay/real/. When the change is actually applied, MODE is
appended to BIN_DIR/.assay/log, so the checkup can tell "the test ignored it" from "nothing to change".

Only the channel a mode changes is captured; the others stay connected to the caller, so a program
writing to /dev/full or comparing its input with its output still sees the real descriptors.

Modes:
  through    change nothing, capture nothing (control for the modes below stderr)
  buffered   change nothing, capture both outputs and replay them (control for stdout and stderr)
  stdout     drop standard output when there is some
  stderr     drop standard error when there is some
  status     exit 1 instead of 0, and 0 instead of a failure or a crash
  exit-code  fail with a different code (n becomes n + 1)
  crash      die from SIGSEGV instead of exiting with a failure code
  files      append a byte to each file the program created or changed under the working
             directory or named on its command line
"""
import os
import signal
import subprocess
import sys

MAX_FILES = 2000


def snapshot(args):
    """Size and mtime of regular files under the working directory (depth 3) and named in args."""
    seen, complete = {}, True
    cwd = os.getcwd()
    if cwd != "/":
        for root, dirs, files in os.walk(cwd):
            if root[len(cwd):].count(os.sep) >= 3:
                dirs[:] = []
            for f in files:
                if len(seen) >= MAX_FILES:
                    return seen, False
                p = os.path.join(root, f)
                try:
                    st = os.lstat(p)
                except OSError:
                    continue
                seen[p] = (st.st_size, st.st_mtime_ns, st.st_ino)
    for a in args:
        p = os.path.abspath(a)
        try:
            st = os.lstat(p)
        except (OSError, ValueError):
            continue
        if os.path.isfile(p):
            seen[p] = (st.st_size, st.st_mtime_ns, st.st_ino)
    return seen, complete


def main():
    mode, bindir, argv0, args = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
    name = os.path.basename(argv0)
    real = os.path.join(bindir, ".assay", "real", name)
    changed = []

    before = snapshot(args) if mode == "files" else None
    pipe = lambda captured: subprocess.PIPE if captured else None
    p = subprocess.Popen([name, *args], executable=real, stdout=pipe(mode in ("stdout", "buffered")),
                         stderr=pipe(mode in ("stderr", "buffered")))
    out, err = p.communicate()
    code = p.returncode

    if mode == "stdout" and out:
        out = b""
        changed.append(mode)
    elif mode == "stderr" and err:
        err = b""
        changed.append(mode)
    elif mode == "status":
        code = 1 if code == 0 else 0
        changed.append(mode)
    elif mode == "exit-code" and code > 0:
        code = code + 1 if code < 255 else 254
        changed.append(mode)
    elif mode == "crash" and code > 0:
        code = -signal.SIGSEGV
        changed.append(mode)
    elif mode == "files":
        after, complete = snapshot(args)
        if not (before[1] and complete):
            changed.append("files-too-many")
        for path, stat in after.items():
            if before[0].get(path) != stat:
                try:
                    with open(path, "ab") as f:
                        f.write(b"#")
                    changed.append(mode)
                except OSError:
                    pass

    if changed:
        try:
            with open(os.path.join(bindir, ".assay", "log"), "a") as f:
                f.write("\n".join(sorted(set(changed))) + "\n")
        except OSError:
            pass

    try:
        if out:
            sys.stdout.buffer.write(out)
            sys.stdout.buffer.flush()
    except BrokenPipeError:
        code = -signal.SIGPIPE
    except OSError:
        code = code or 1
    try:
        if err:
            sys.stderr.buffer.write(err)
            sys.stderr.buffer.flush()
    except OSError:
        pass
    if code < 0:
        try:
            signal.signal(-code, signal.SIG_DFL)
        except (OSError, ValueError):
            pass
        os.kill(os.getpid(), -code)
    os._exit(code)


main()
