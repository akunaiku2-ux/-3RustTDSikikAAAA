"""Check TG Cloud's storage screen by visible label only; never inspect data content.

Usage: android-storage-ui.py <ui.xml> <mode> <package> [rotation]

Modes: ready, review, previously-active, unavailable, unsupported-schema.
The queue rows are read from the same labels the Compose screen renders; the count shown
beside a label is read by position so fixture IDs can never be mistaken for counts.
"""
import re
import sys
import xml.etree.ElementTree as ET

READY = "Penyimpanan siap · Telegram nonaktif"
UNAVAILABLE = "Penyimpanan lokal tidak dapat dibuka."
UNSUPPORTED = "Format database lokal tidak dikenali."
RETRY = "Coba lagi"
ROWS = [
    "Menunggu",
    "Berjalan (terakhir tercatat)",
    "Selesai",
    "Perlu tinjauan",
    "Sumber perlu diperbaiki",
]
BOUNDS = re.compile(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]")


def origin(bounds):
    match = BOUNDS.fullmatch(bounds)
    if not match:
        return None
    left, top, right, bottom = map(int, match.groups())
    return (left + right) // 2, (top + bottom) // 2


def main():
    path, mode, package = sys.argv[1:4]
    rotation = sys.argv[4] if len(sys.argv) > 4 else "any"
    root = ET.parse(path).getroot()
    if rotation != "any" and root.get("rotation") != rotation:
        return False

    nodes = [node for node in root.iter("node") if node.get("package") == package]
    labels = [node.get("text", "") for node in nodes] + [
        node.get("content-desc", "") for node in nodes
    ]

    def has(label):
        return any(text == label or text.startswith(label) for text in labels)

    def count_beside(label):
        """A count is any digit-only label to the right of the row label."""
        row = next((node for node in nodes if node.get("text") == label), None)
        if row is None:
            return 0
        row_point = origin(row.get("bounds", ""))
        if row_point is None:
            return 0
        for node in nodes:
            text = node.get("text", "")
            if node is row or not text.isdigit():
                continue
            point = origin(node.get("bounds", ""))
            if point and point[1] == row_point[1] and point[0] > row_point[0]:
                return int(text)
        return 0

    if mode == "unavailable":
        return has(UNAVAILABLE) and has(RETRY) and not any(has(row) for row in ROWS)
    if mode == "unsupported-schema":
        return has(UNSUPPORTED) and not has(RETRY) and not any(has(row) for row in ROWS)
    if not (has(READY) and all(has(row) for row in ROWS)):
        return False
    if mode == "review":
        return count_beside("Perlu tinjauan") >= 1
    if mode == "previously-active":
        return count_beside("Berjalan (terakhir tercatat)") >= 1
    # Fixture identifiers must never be rendered as text.
    return not any(str(number) in text for text in labels for number in range(83001, 83007))


if __name__ == "__main__":
    raise SystemExit(0 if main() else 1)
