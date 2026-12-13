"""Locate fixture UI controls without logging device UI or document data."""
import re
import sys
import xml.etree.ElementTree as ET

path, mode, package = sys.argv[1:]
selectors = {
    "airplane": ("settings", {"Airplane mode", "Mode pesawat"}),
    "pick": ("app", {"Check a local file", "Periksa file lokal"}),
    "picker": ("documents", set()),
    "roots": ("documents", {"Show roots", "Open navigation drawer", "Tampilkan root"}),
    "downloads": ("documents", {"Downloads", "Unduhan"}),
    "small": ("documents", {"tgc-probe-small.txt"}),
    "large": ("documents", {"tgc-probe-large.txt"}),
    "readable": ("app", {"File readable: 24 bytes. Nothing saved or uploaded.",
                         "File dapat dibaca: 24 bita. Tidak disimpan atau diunggah."}),
    "too-large": ("app", {"File exceeds the 16 MiB check limit.",
                          "File melebihi batas pemeriksaan 16 MiB."}),
    "cancelled": ("app", {"No file selected.", "Tidak ada file dipilih."}),
}
source, labels = selectors[mode]
root = ET.parse(path).getroot()
packages = {
    "app": {package},
    "settings": {"com.android.settings"},
    "documents": {"com.android.documentsui", "com.google.android.documentsui"},
}[source]
nodes = [node for node in root.iter("node") if node.get("package") in packages]
if source == "app" and any("tgc-probe-" in node.get("text", "") for node in nodes):
    raise SystemExit(1)
if mode == "picker":
    raise SystemExit(not nodes)
for node in nodes:
    if node.get("text") not in labels and node.get("content-desc") not in labels:
        continue
    bounds = re.fullmatch(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", node.get("bounds", ""))
    if not bounds:
        continue
    left, top, right, bottom = map(int, bounds.groups())
    if right > left and bottom > top:
        print((left + right) // 2, (top + bottom) // 2)
        raise SystemExit(0)
raise SystemExit(1)
