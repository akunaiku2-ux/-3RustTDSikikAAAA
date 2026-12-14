"""Check only the installed app's expected storage/queue UI labels."""
import sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
mode = sys.argv[2]
rotation = sys.argv[4]
if rotation != "any" and root.get("rotation") != rotation:
    raise SystemExit(1)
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
counts = {
    "ready": ("Waiting: 0 · Previously active: 0 · Complete: 0 · Review: 0 · Source repair: 0",
              "Menunggu: 0 · Tercatat aktif: 0 · Selesai: 0 · Tinjau: 0 · Perbaiki sumber: 0"),
    "queued": ("Waiting: 1 · Previously active: 0 · Complete: 0 · Review: 0 · Source repair: 0",
               "Menunggu: 1 · Tercatat aktif: 0 · Selesai: 0 · Tinjau: 0 · Perbaiki sumber: 0"),
    "previously-active": ("Waiting: 0 · Previously active: 1 · Complete: 0 · Review: 0 · Source repair: 0",
                          "Menunggu: 0 · Tercatat aktif: 1 · Selesai: 0 · Tinjau: 0 · Perbaiki sumber: 0"),
    "review": ("Waiting: 1 · Previously active: 0 · Complete: 0 · Review: 1 · Source repair: 0",
               "Menunggu: 1 · Tercatat aktif: 0 · Selesai: 0 · Tinjau: 1 · Perbaiki sumber: 0"),
}
retry_action = ("Retry opening storage", "Coba buka penyimpanan lagi")
if mode == "unavailable":
    found = any(text.startswith(unavailable) for text in texts) and any(
        text in retry_action for text in texts
    ) and not any(
        text.startswith(("Offline queue:", "Antrean offline:")) for text in texts
    )
elif mode == "unsupported-schema":
    found = any(text.startswith(unsupported) for text in texts) and not any(
        text in retry_action or text.startswith(("Offline queue:", "Antrean offline:"))
        for text in texts
    )
else:
    found = any(text.startswith(ready) for text in texts) and any(
        text in summary[mode] for text in texts
    ) and any(text in counts[mode] for text in texts) and not any(
        text in retry_action for text in texts
    ) and not any(
        str(id_) in text for text in texts for id_ in range(83001, 83007)
    )
raise SystemExit(not found)
