"""Guard string-set parity so a new UI string cannot fail the lint gate in CI.

Android lint fails on MissingTranslation, and that failure only shows up after a
full Gradle run. This check runs in seconds on the host and names the gap directly.
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

RES = Path("android/app/src/main/res")


def declared(path: Path) -> dict[str, bool]:
    """Map resource name -> translatable flag for one resource file."""
    tree = ET.parse(path)
    found = {}
    for node in tree.getroot():
        if node.tag not in {"string", "plurals"}:
            continue
        name = node.get("name")
        if name:
            found[name] = node.get("translatable") != "false"
    return found


def main() -> int:
    base = declared(RES / "values/strings.xml")
    problems = []
    for locale_dir in sorted(RES.glob("values-*")):
        translated = declared(locale_dir / "strings.xml")
        for name, translatable in base.items():
            if translatable and name not in translated:
                problems.append(f"{locale_dir.name}: missing {name}")
        for name in translated:
            if name not in base:
                problems.append(f"{locale_dir.name}: unknown {name}")
    # Every %1$d placeholder must survive translation.
    for locale_dir in sorted(RES.glob("values-*")):
        base_tree = (RES / "values/strings.xml").read_text()
        other_tree = (locale_dir / "strings.xml").read_text()
        for name in re.findall(r'<string name="([^"]+)">([^<]*)</string>', base_tree):
            count = name[1].count("%1$d")
            match = re.search(rf'<string name="{re.escape(name[0])}">([^<]*)</string>', other_tree)
            if match and count != match[1].count("%1$d"):
                problems.append(f"{locale_dir.name}: placeholder mismatch in {name[0]}")
    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        return 1
    print("Android string parity passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
