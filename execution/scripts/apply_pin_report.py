#!/usr/bin/env python3
"""Tappa 1.2.4 (blueprint 1.2.0 §3): fissa nella base i commit, le licenze, i pesi e le parti eseguibili letti sul PC
da `base_pin` (rapporto `.tmp\\r12\\pin-report.json`, copia ridotta in `execution/data/`).

Regole:
- commit: quello intero letto (stessa versione se la base aveva già un commit; ultimo del ramo se mancava);
- licenza: si scrive quella dichiarata da GitHub solo se la base diceva `unknown`; se GitHub non la sa, resta `unknown`
  e la voce non si installa (S-08);
- peso e parti eseguibili: misurati sui componenti importati al commit (solo plugin e skill); per connettori e
  programmi restano quelli del catalogo;
- `source.checked_at`: data della lettura.
Uso: python3 execution/scripts/apply_pin_report.py <pin-report.json> [--check]
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / "app/core/seed/ecosystem-base.json"
COPY = ROOT / "execution/data/pin-report-2026-12-12.json"
COMMERCIAL = {"MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "CC-BY-4.0", "CC-BY-SA-4.0", "MPL-2.0", "0BSD", "Unlicense"}


def yn(v):
    return "yes" if v else "no"


def main():
    report = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8-sig"))
    checked = "2026-12-12"
    base_text = BASE.read_text(encoding="utf-8")
    base = json.loads(base_text)
    by_id = {e["id"]: e for e in base["entries"]}
    changed = {"commit": 0, "license": 0, "weight": 0, "executes": 0}
    for r in report["entries"]:
        e = by_id.get(r["id"])
        if e is None or r.get("error") or not r.get("commit"):
            continue
        if e["source"].get("commit") != r["commit"]:
            e["source"]["commit"] = r["commit"]
            changed["commit"] += 1
        e["source"]["checked_at"] = checked
        lic = r.get("license_api") or "unknown"
        if e.get("license", "unknown") == "unknown" and lic not in ("unknown", "NOASSERTION", "other"):
            e["license"] = lic
            changed["license"] += 1
            if e.get("license_use") == "unknown" and lic in COMMERCIAL:
                e["license_use"] = "commercial"
        a = r.get("audit")
        if a and r.get("import", {}).get("status") == "completed" and a.get("components", 0) > 0:
            w = a["weight"]
            e["weight"] = {"skills_visible": w["skills_visible"], "description_chars": w["description_chars"], "measured": True}
            changed["weight"] += 1
            x = a["executes"]
            ex = dict(e.get("executes", {}))
            ex.update({"hooks": yn(x["hooks"]), "mcp": yn(x["mcp"]), "programs": yn(x["programs"]), "measured": True})
            ex.setdefault("network", "unknown")
            ex["note"] = f"Misurato il {checked} al commit {r['commit'][:7]} (componenti importati e verificati sul PC, base_pin)."
            if x.get("parts"):
                ex["details"] = x["parts"][:10]
            else:
                ex.pop("details", None)
            e["executes"] = ex
            changed["executes"] += 1
    out = json.dumps(base, ensure_ascii=False, indent=2) + "\n"
    if "--check" in sys.argv:
        print("uguale" if out == base_text else "diverso")
        return
    BASE.write_text(out, encoding="utf-8")
    # Copia ridotta del rapporto: solo dati pubblici letti da GitHub e dalla verifica (niente percorsi del PC).
    slim = {k: report[k] for k in ("kind", "version", "started_unix", "finished_unix", "checked", "requests", "audit_run", "summary")}
    slim["entries"] = [{k: v for k, v in r.items() if k != "audit"} | ({"audit": {k: r["audit"][k] for k in ("components", "by_type", "outcomes", "blocked", "weight", "executes")}} if r.get("audit") else {}) for r in report["entries"]]
    COPY.write_text(json.dumps(slim, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(changed)


if __name__ == "__main__":
    main()
