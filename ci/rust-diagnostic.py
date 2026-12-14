"""Turn a captured Rust tool output file into compact, readable annotations.

The Actions log download host is not reachable from every agent sandbox; annotations are
reachable through the checks API. This prints at most ten short blocks, each starting at an
`error`/`warning:` line, scrubbing absolute runner paths.
"""
import re
import sys

MAX_BLOCKS = 10
CONTEXT = 6
PATH = re.compile(r"/home/runner/work/[^/\s]+/[^/\s]+/")
START = re.compile(r"^(error(\[[A-Z0-9]+\])?(:|\[)|warning:)")

mode = sys.argv[1]
path = sys.argv[2]
with open(path, encoding="utf-8", errors="replace") as handle:
    lines = [PATH.sub("", line.rstrip()) for line in handle]

if mode == "--diff":
    # rustfmt --check prints a unified diff; emit it verbatim so it can be applied.
    text = "\n".join(lines)
    chunk = 3000
    for number, start in enumerate(range(0, max(len(text), 1), chunk), 1):
        message = text[start:start + chunk].replace("%", "%25").replace("\r", "").replace("\n", "%0A")
        print(f"::error title=rustfmt diff part {number}::{message}")
    raise SystemExit(0)

blocks = []
index = 0
while index < len(lines) and len(blocks) < MAX_BLOCKS:
    if START.match(lines[index].strip()):
        block = lines[index:index + CONTEXT]
        while block and not block[-1].strip():
            block.pop()
        if block:
            blocks.append("\n".join(block))
        index += CONTEXT
    else:
        index += 1

if not blocks:
    tail = [line for line in lines[-25:] if line.strip()]
    blocks = ["\n".join(tail)] if tail else ["(no output captured)"]

for number, block in enumerate(blocks, 1):
    message = block.replace("%", "%25").replace("\r", "").replace("\n", "%0A")
    print(f"::error title=Rust diagnostic {number}::{message}")
