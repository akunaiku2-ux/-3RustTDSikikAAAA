"""Check TG Cloud's redacted storage screen by visible label, never by data content."""
import sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
mode = sys.argv[2]
package = sys.argv[3]
rotation = sys.argv[4] if len(sys.argv) > 4 else "any"
if rotation != "any" and root.get("rotation") != rotation:
    raise SystemExit(1)

texts = [node.get("text", "") for node in root.iter("node") if node.get("package") == package]
descriptions = [node.get("content-desc", "") for node in root.iter("node") if node.get("package") == package]
all_text = texts + descriptions

ready = "Penyimpanan siap · Telegram nonaktif"
unavailable = "Penyimpanan lokal tidak dapat dibuka."
unsupported = "Format database lokal tidak dikenali."
retry = "Coba lagi"
queue_rows = ["Menunggu", "Berjalan (terakhir tercatat)", "Selesai", "Perlu tinjauan", "Sumber perlu diperbaiki"]


def has(prefix):
    return any(text.startswith(prefix) or text == prefix for text in all_text)


def row_value(label):
    """Read the numeric value that follows a queue row label in the same column."""
    values = []
    for node in root.iter("node"):
        if node.get("package") != package:
            continue
        if node.get("text") == label:
            bounds = node.get("bounds", "")
            left, top = _origin(bounds)
            for other in root.iter("node"):
                if other.get("package") != package or other is node:
                    continue
                other_left, other_top = _origin(other.get("bounds", ""))
                if abs(other_top - top) <= 24 and other_left > left:
                    text = other.get("text", "")
                    if text.isdigit():
                        values.append(int(text))
    return values[0] if values else 0


def _origin(bounds):
    try:
        left, rest = bounds.strip("[]").split("][")
        x = int(left.split(",")[0])
        y = int(left.split(",")[1])
        return x, y
    except (ValueError, IndexError):
        return -1, -1


texts = [node.get("text", "") for node in root.iter("node")
         if node.get("package") == sys.argv[3]]
ready = ("Local storage ready.", "Penyimpanan lokal siap.")
unavailable = ("Could not open local storage.", "Penyimpanan lokal tidak dapat dibuka.")
unsupported = ("This version cannot open the local database format.",
               "Versi ini tidak dapat membuka format database lokal.")
summary = {
    "ready": ("Offline queue: no jobs yet.", "Antrean offline: belum ada pekerjaan."),
    "queued": ("Offline queue: jobs waiting.", "Antrean offline: ada pekerjaan menunggu."),
    "previously-active": ("Offline queue: a job was last recorded as active.",
                          "Antrean offline: satu pekerjaan terakhir tercatat aktif."),
    "completed": ("Offline queue: jobs completed.", "Antrean offline: pekerjaan selesai."),
    "source-blocked": ("Offline queue: a local source needs repair.",
                       "Antrean offline: sumber lokal perlu diperbaiki."),
    "review": ("Offline queue: a transfer needs review.", "Antrean offline: transfer perlu ditinjau."),
}
retry_action = ("Retry opening storage", "Coba buka penyimpanan lagi")
if mode == "unavailable":
    found = has(unavailable) and has(retry) and not any(has(row) for row in queue_rows)
elif mode == "unsupported-schema":
    found = has(unsupported) and not has(retry) and not any(has(row) for row in queue_rows)
elif mode == "review":
    found = has(ready) and row_value("Perlu tinjauan") >= 1
elif mode == "previously-active":
    found = has(ready) and row_value("Berjalan (terakhir tercatat)") >= 1
else:
    found = has(ready) and all(has(row) for row in queue_rows)
    # Fixture identifiers must never be rendered, even though only labels are counted.
    found = found and not any(str(identifier) in text for text in texts for identifier in range(83001, 83007))

raise SystemExit(0 if found else 1)
