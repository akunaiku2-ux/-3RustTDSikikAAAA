"""Surface only Gradle's exception summary via check annotations."""
import re
import sys
from pathlib import Path

text = Path(sys.argv[1]).read_text(errors="replace")
section = text.partition("* What went wrong:")[2].partition("\n* ")[0]
def sanitize(raw):
    raw = re.sub(r"\x1b\[[0-9;]*m", "", raw)
    raw = re.sub(r"(?:https?://|/)[^\s\])'\"]+", "[location]", raw)
    raw = re.sub(r"[A-Za-z0-9_+=-]{24,}", "[redacted]", raw)
    if re.search(r"token|password|secret|credential|authorization", raw, re.I):
        return None
    return re.sub(r"[^-a-zA-Z0-9 _.,:;()\[\]'=+<>]", "?", raw)


# The first lines name the failed task; the deepest cause is at the end of the chain, so
# emit both and let the run summary show which network call or artifact failed.
section_lines = [line.strip() for line in section.splitlines() if line.strip()]
picked = section_lines[:5]
if len(section_lines) > 5:
    picked += ["..."] + section_lines[-3:]
reported = set()
for raw in picked:
    if raw == "...":
        print("::notice title=Gradle summary::cause chain continues")
        continue
    line = sanitize(raw)
    if line is None or line in reported:
        continue
    reported.add(line)
    print(f"::error title=Gradle summary::{line[:240]}")

# Surface transport classifications without the repository URL or raw exception.
for code in sorted(set(re.findall(r"(?:status code|status)\s+([45]\d\d)\b", section, re.I))):
    print(f"::error title=Gradle repository status::HTTP {code}")
# Only map exact known HTTPS hosts on HTTP failure lines to fixed labels.
# Never emit a URL, path, query string, unrecognized host or userinfo.
known_repositories = {
    "repo.maven.apache.org": "Maven Central",
    "repo1.maven.org": "Maven Central",
    "dl.google.com": "Google Maven",
    "maven.google.com": "Google Maven",
    "maven-central.storage-download.googleapis.com": "Maven Central mirror",
    "plugins.gradle.org": "Gradle Plugin Portal",
}
failures = set()
for line in section.splitlines():
    status = re.search(r"(?:status code|status)\s+([45]\d\d)\b", line, re.I)
    if not status:
        continue
    for host in re.findall(r"https://([A-Za-z0-9.-]+)(?=/)", line):
        if host.lower() in known_repositories:
            failures.add((known_repositories[host.lower()], status[1]))
for repository, code in sorted(failures):
    print(f"::error title=Gradle repository origin::{repository} HTTP {code}")
# The transport line is the only place that says which repository answered badly (or that
# a repository did not answer at all); emit it sanitized, without the URL.
transport = 0
for raw in section.splitlines():
    if transport >= 4:
        break
    if not re.search(r"Received status|status code|Could not (GET|HEAD)", raw, re.I):
        continue
    line = sanitize(raw.strip())
    if line is None:
        continue
    print(f"::error title=Gradle transport::{line[:240]}")
    transport += 1
# The searched-locations list names the repositories; keep it as a fixed label list.
searched = []
for raw in section.splitlines():
    if "Searched in the following locations" in raw:
        continue
    for host in re.findall(r"https://([A-Za-z0-9.-]+)(?=/)", raw):
        label = known_repositories.get(host.lower())
        if label and label not in searched:
            searched.append(label)
if searched:
    print("::error title=Gradle searched repositories::%s" % ", ".join(searched))
for marker, detail in (
    (r"read timed out|connect timed out|connection timed out", "repository timeout"),
    (r"unknownhostexception|unknown host|temporary failure in name resolution", "repository DNS failure"),
    (r"pkix path|sslhandshakeexception|handshake_failure", "repository TLS failure"),
    (r"could not find .+?:.+?:[^\s]+", "dependency not found"),
):
    if re.search(marker, section, re.I):
        print(f"::error title=Gradle repository detail::{detail}")

# Compiler output is from the checked-out sources plus generated bindings. Expose
# only known classifications, not filenames, source text, or paths from the log.
for marker in (
    "Unresolved reference",
    "incompatible version of Kotlin",
    "Cannot inline bytecode",
    "Inconsistent JVM-target",
    "Type mismatch",
    "Argument type mismatch",
    "Cannot infer type",
    "None of the following candidates",
    "Suspension functions can only be called",
    "must be initialized",
):
    if any(marker.lower() in line.lower() for line in text.splitlines() if line.startswith("e:")):
        print(f"::error title=Kotlin compiler::{marker}")

for line in text.splitlines():
    if not line.startswith("e:"):
        continue
    match = re.search(r"\b(MainActivity|tg_core)\.kt:(\d+):\d+.*Unresolved reference '([a-zA-Z][a-zA-Z0-9_]{0,50})'", line)
    if match and match[3] in {
        "uniffi", "tg_core", "LocalStorageStatus", "prepareLocalStorage",
        "kotlinx", "Dispatchers", "asCoroutineDispatcher", "CoroutineScope",
        "CancellableContinuation", "InternalCoroutinesApi", "Build", "value", "entries",
        "Native", "Structure", "Library", "Callback", "Pointer", "sun", "jna",
    }:
        print(f"::error title=Kotlin reference::{match[1]}:{match[2]} {match[3]}")

# Precise Kotlin errors from our own sources. The compiler prints `e: file:line:col`.
# Emit them with a short context so a sandbox that cannot download hosted logs can still
# act on them; only the checked-out source text is shown, and paths are made relative.
path = re.compile(r"(?:/home/runner/work/[^/]+/[^/]+/|[A-Za-z]:\\\\[^:]+?)")
lines = [path.sub("", line.rstrip()) for line in text.splitlines()]
shown = 0
for index, line in enumerate(lines):
    if not line.startswith("e: ") or shown >= 8:
        continue
    block = [line] + [
        part for part in lines[index + 1:index + 3]
        if part.strip() and not part.startswith(("e: ", "*", "> "))
    ]
    message = "\n".join(part for part in block if part.strip())
    print(f"::error title=Kotlin diagnostic {shown + 1}::{message.replace('%', '%25').replace(chr(10), '%0A')}")
    shown += 1

# DEX merger failures list duplicate classes. Show the class names (our own artifacts) so
# the offending dependency pair is identifiable without the hosted log.
lines = text.splitlines()
for index, line in enumerate(lines):
    if "Error while merging dex archives" not in line and "Duplicate class" not in line:
        continue
    for detail in lines[index:index + 4]:
        cleaned = detail.strip().lstrip("> ").strip()
        if cleaned:
            print(f"::error title=DEX merge::{cleaned[:240].replace('%', '%25')}")
    break
