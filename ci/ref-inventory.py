"""Summarize pinned upstream Git trees without extracting or executing their files."""
import hashlib
import json
import re
import subprocess
import tarfile
import tempfile
from collections import Counter
from pathlib import Path, PurePosixPath

SOURCE = {"c", "cpp", "dart", "go", "h", "java", "js", "kt", "kts", "rs", "sql", "ts", "tsx"}
MANIFESTS = {"Cargo.toml", "go.mod", "package.json", "pubspec.yaml", "libs.versions.toml"}
LICENSE_NAME = re.compile(r"^(?:LICENSE|LICENCE|COPYING|NOTICE)(?:[-.].*)?$", re.I)
TODO = re.compile(rb"\b(TODO|FIXME)\b")


def inventory(directory, sha):
    counts, lines, markers = Counter(), Counter(), Counter()
    roots, manifests, licenses = set(), [], {}
    with subprocess.Popen(["git", "archive", sha], cwd=directory, stdout=subprocess.PIPE) as git:
        with tarfile.open(fileobj=git.stdout, mode="r|") as archive:
            for member in archive:
                path = PurePosixPath(member.name)
                roots.add(path.parts[0])
                if not member.isfile():
                    continue
                if path.name in MANIFESTS:
                    manifests.append(member.name)
                ext = path.suffix.removeprefix(".")
                license_file = len(path.parts) == 1 and LICENSE_NAME.fullmatch(path.name)
                if not license_file and ext not in SOURCE:
                    continue
                data = archive.extractfile(member).read()
                if license_file:
                    licenses[member.name] = hashlib.sha256(data).hexdigest()
                if ext in SOURCE:
                    counts[ext] += 1
                    lines[ext] += data.count(b"\n") + bool(data and not data.endswith(b"\n"))
                    markers.update(match.decode("ascii") for match in TODO.findall(data))
        if git.wait() != 0:
            raise subprocess.CalledProcessError(git.returncode, git.args)
    return dict(roots=sorted(roots), manifests=sorted(manifests), licenses_sha256=licenses,
                source_by_extension=counts, physical_lines=lines, todo_fixme_tokens=markers)


def main():
    output = Path("inventory")
    output.mkdir(exist_ok=True)
    for row in Path("ci/references.tsv").read_text().splitlines():
        repo, sha = row.split("\t")
        if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo) or not re.fullmatch(r"[0-9a-f]{40}", sha):
            raise ValueError("Invalid reference pin")
        name = repo.replace("/", "--")
        try:
            with tempfile.TemporaryDirectory() as directory:
                subprocess.run(["git", "init", "--quiet"], cwd=directory, check=True)
                subprocess.run(["git", "fetch", "--quiet", "--depth=1", "--no-tags",
                                f"https://github.com/{repo}.git", sha], cwd=directory, check=True)
                details = inventory(directory, sha)
        except (OSError, tarfile.TarError, subprocess.CalledProcessError) as error:
            details = {"status": "unavailable", "error_type": type(error).__name__}
        (output / f"{name}.json").write_text(
            json.dumps({"repo": repo, "commit": sha, **details}, indent=2, sort_keys=True) + "\n"
        )
        # Publish only the numeric summary: artifact blob storage may be inaccessible to reviewers.
        if "physical_lines" in details:
            lines = ", ".join(f"{ext}={count}" for ext, count in sorted(details["physical_lines"].items()))
            markers = details["todo_fixme_tokens"]
            print(f"::notice title=Reference inventory::{repo} at {sha}: {lines}; "
                  f"TODO={markers['TODO']}, FIXME={markers['FIXME']}")
        else:
            print(f"::warning title=Reference unavailable::{repo} at {sha}: {details['error_type']}")


if __name__ == "__main__":
    main()
