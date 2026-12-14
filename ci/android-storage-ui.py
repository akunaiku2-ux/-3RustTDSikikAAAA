"""Check TG Cloud's storage screen by visible label only; never inspect data content.

Usage: android-storage-ui.py <ui.xml> <mode> <package> [rotation]

Modes: ready, review, previously-active, unavailable, unsupported-schema.
Every failed expectation is printed, so CI can annotate *why* a screen did not match
instead of only that it did not. Counts are read by position, so a synthetic fixture
identifier can never be mistaken for a queue count.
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
FIXTURE_IDS = range(83001, 83007)
BOUNDS = re.compile(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]")
# A row's count may shift slightly between portrait and landscape layouts, so the count is
# the digit-only label nearest the row's baseline on the right, never simply the first one.
ROW_TOLERANCE = 120
# The queue list is a LazyColumn. In landscape the visible window is short, so only the
# rows that fit are rendered; the checker accepts a contiguous prefix of the rows instead of
# demanding all five at once.
MIN_ROWS = 2


def centre(bounds):
    match = BOUNDS.fullmatch(bounds)
    if not match:
        return None
    left, top, right, bottom = map(int, match.groups())
    return (left + right) // 2, (top + bottom) // 2


class Screen:
    def __init__(self, path, package, rotation, mode):
        self.root = ET.parse(path).getroot()
        self.package = package
        self.rotation = rotation
        self.mode = mode
        self.problems = []
        every_node = list(self.root.iter("node"))
        self.nodes = [node for node in every_node if node.get("package") == package]
        # Diagnostics only: package names, counts and the rotation, never screen text.
        self.window_report = "%s node(s), packages: %s, rotation %s" % (
            len(every_node),
            ", ".join(sorted({str(node.get("package")) for node in every_node})[:6]) or "none",
            self.root.get("rotation"),
        )
        labels = [node.get("text", "") for node in self.nodes]
        labels += [node.get("content-desc", "") for node in self.nodes]
        self.labels = labels

    def fail(self, message):
        self.problems.append(message)
        return False

    def has(self, label):
        return any(text == label or text.startswith(label) for text in self.labels)

    def count_beside(self, label):
        """Return the digit-only label sitting to the right of a queue row label."""
        row = next((node for node in self.nodes if node.get("text") == label), None)
        if row is None:
            return 0
        row_point = centre(row.get("bounds", ""))
        if row_point is None:
            return 0
        best = None
        for node in self.nodes:
            text = str(node.get("text", ""))
            if node is row or not text.isdigit():
                continue
            point = centre(node.get("bounds", ""))
            if point is None or point[0] <= row_point[0]:
                continue
            distance = abs(point[1] - row_point[1])
            if distance <= ROW_TOLERANCE and (best is None or distance < best[0]):
                best = (distance, int(text))
        return 0 if best is None else best[1]

    def check(self):
        if not self.nodes:
            return self.fail("the UI dump contains no %s window; saw %s" % (self.package, self.window_report))
        if self.rotation != "any" and self.root.get("rotation") != self.rotation:
            return self.fail(
                "expected rotation %s but the dump reports %s"
                % (self.rotation, self.root.get("rotation"))
            )
        if self.mode == "unavailable":
            return self.check_unavailable()
        if self.mode == "unsupported-schema":
            return self.check_unsupported()
        return self.check_ready()

    def check_unavailable(self):
        ok = self.has(UNAVAILABLE) or self.fail("the unavailable title is missing")
        if not self.has(RETRY):
            ok = self.fail("the retry action is missing")
        leaked = [row for row in ROWS if self.has(row)]
        if leaked:
            ok = self.fail("queue rows are shown while storage is unavailable: %s" % ", ".join(leaked))
        return ok

    def check_unsupported(self):
        ok = self.has(UNSUPPORTED) or self.fail("the unsupported-schema title is missing")
        if self.has(RETRY):
            ok = self.fail("a retry action is shown for an unsupported schema")
        return ok

    def visible_rows(self):
        """Rows on screen, as a contiguous run starting at Menunggu."""
        seen = 0
        for row in ROWS:
            if self.has(row):
                seen += 1
            else:
                break
        return seen

    def check_ready(self):
        ok = self.has(READY) or self.fail("the ready subtitle is missing")
        visible = self.visible_rows()
        # Portrait has room for the whole queue summary; landscape renders only the rows
        # that fit in the LazyColumn viewport, so a contiguous run is enough there.
        portrait = self.root.get("rotation") == "0"
        minimum = len(ROWS) if portrait else MIN_ROWS
        if visible < minimum:
            ok = self.fail(
                "only %s of the %s queue rows are on screen: %s"
                % (visible, len(ROWS), ", ".join(ROWS[visible:]))
            )
        if self.mode == "review":
            count = self.count_beside("Perlu tinjauan")
            if count < 1:
                ok = self.fail("the review count is %s, expected at least 1" % count)
        if self.mode == "previously-active":
            count = self.count_beside("Berjalan (terakhir tercatat)")
            if count < 1:
                ok = self.fail("the previously-active count is %s, expected at least 1" % count)
        # Synthetic fixture identifiers must never be rendered as text.
        leaked = sorted(
            {str(number) for number in FIXTURE_IDS for text in self.labels if str(number) in text}
        )
        if leaked:
            ok = self.fail("fixture identifiers were rendered: %s" % ", ".join(leaked))
        return ok


def main():
    path, mode, package = sys.argv[1:4]
    rotation = sys.argv[4] if len(sys.argv) > 4 else "any"
    screen = Screen(path, package, rotation, mode)
    matched = screen.check()
    for problem in screen.problems:
        print("storage UI check: %s" % problem, file=sys.stderr)
    return 0 if matched else 1


if __name__ == "__main__":
    raise SystemExit(main())
