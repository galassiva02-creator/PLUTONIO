#!/usr/bin/env python3
"""Estrae le righe del catalogo della nuova architettura in execution/data/catalog-levels.csv (blueprint 1.2.0 §3).

Fonte: `02-catalogo-completo.md` §3 (studio «Nuova architettura di Plutonio», 2026-12-12), tabelle per settore con 11
colonne. Nessun accesso alla rete. Il CSV è il dato: una decisione di livello si cambia lì, non nel codice.

Uso: python3 execution/scripts/extract_catalog.py <percorso di 02-catalogo-completo.md>
"""
import csv
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "execution" / "data" / "catalog-levels.csv"

SECTORS = {
    1: "design", 2: "ui-ux", 3: "web-frontend", 4: "backend", 5: "desktop-mobile", 6: "marketing-social",
    7: "ricerca", 8: "browser-dati", 9: "documenti", 10: "automazioni", 11: "video-audio", 12: "sicurezza",
    13: "qualita", 14: "memoria", 15: "metodo", 16: "connettori", 17: "programmi-locali",
}
MODULES = {
    "Design e Web": "design-web", "Sviluppo": "sviluppo", "Marketing e SEO": "marketing-seo",
    "Video e Audio": "video-audio", "Ricerca e Dati": "ricerca-dati", "Automazioni": "automazioni", "Sicurezza": "sicurezza",
}
LICENSES = ["Apache-2.0", "MIT", "BSD-3-Clause", "BSD-2-Clause", "AGPL-3.0", "GPL-3.0", "MPL-2.0", "ISC", "CC BY-NC", "PolyForm Noncommercial", "Elastic", "Proprietaria", "proprietaria"]


def plain(cell: str) -> str:
    return re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", cell).replace("`", "").replace("**", "").strip()


def level_of(cell: str):
    t = plain(cell)
    for lv in ("STANDARD", "AVANZATO", "SPECIALISTICO", "ESCLUSO"):
        if t.startswith(lv):
            module = ""
            if lv == "AVANZATO":
                for name, mid in MODULES.items():
                    if name in t:
                        module = mid
            return lv, module, t
    if t.startswith("incluso"):
        return "AVANZATO", "sviluppo", t
    return "RIFERIMENTO", "", t


def main(src: str) -> None:
    rows = []
    sec = None
    for line in pathlib.Path(src).read_text(encoding="utf-8").splitlines():
        m = re.match(r"### 3\.(\d+) ", line)
        if m:
            sec = int(m.group(1))
            continue
        if line.startswith("## 4"):
            sec = None
        if sec is None or not line.startswith("| ") or line.startswith("| Componente") or line.startswith("|---"):
            continue
        c = [x.strip() for x in line.strip().strip("|").split("|")]
        if len(c) != 11:
            raise SystemExit(f"riga con {len(c)} colonne nel settore 3.{sec}: {line[:80]}")
        url = (re.search(r"\((https?://[^)]+)\)", c[2]) or re.search(r"(https?://\S+)", c[2]))
        level, module, level_note = level_of(c[9])
        lic = next((l for l in LICENSES if l in c[5]), "unknown")
        rows.append({
            "sector": SECTORS[sec], "name": plain(c[0]), "type": plain(c[1]), "repository": plain(c[2]),
            "url": url.group(1).rstrip(").,") if url else "", "what": plain(c[3]), "activation": plain(c[4]),
            "weight_and_risks": plain(c[5]), "maintenance": plain(c[6]), "origin": plain(c[7]), "in_base": plain(c[8]),
            "level": level, "module": module, "level_note": level_note, "license_hint": lic, "sheet": plain(c[10]),
        })
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    print(f"{len(rows)} righe in {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main(sys.argv[1])
