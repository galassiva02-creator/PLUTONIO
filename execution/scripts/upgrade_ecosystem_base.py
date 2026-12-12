#!/usr/bin/env python3
"""Porta la base dell'ecosistema allo schema 2.0 (blueprint 1.2.0 §2–§4, D-58).

Entrate:
- app/core/seed/ecosystem-base.json (schema 0.1, 60 voci: fonte di verità dalla 1.0.x in poi; il vecchio generatore
  build_ecosystem_base.py non è più allineato e resta solo come storia);
- execution/data/catalog-levels.csv (righe del catalogo della nuova architettura, da extract_catalog.py);
- execution/data/base-levels.csv (scelte di livello che prevalgono sul catalogo, con il motivo e chi le ha decise).

Uscita: la stessa base allo schema 2.0, con le voci nuove del catalogo come schede (`rollout`, §4). Nessuna rete.
Idempotente: si può rilanciare sulla base già portata allo schema 2.0.

Uso: python3 execution/scripts/upgrade_ecosystem_base.py [--check]
"""
import csv
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
BASE = ROOT / "app" / "core" / "seed" / "ecosystem-base.json"
CATALOG = ROOT / "execution" / "data" / "catalog-levels.csv"
CHOICES = ROOT / "execution" / "data" / "base-levels.csv"
GENERATED_AT = "2026-12-12T12:00:00Z"

# Versione di Plutonio da cui una voce nuova si installa davvero (blueprint §4, D-58 V-1).
ROLLOUT = {"STANDARD": "1.4.0", "AVANZATO": "1.6.0"}
# Voci del catalogo che non diventano schede della base: parti di Plutonio (hanno già voci proprie) e funzioni
# interne di Claude Code.
SKIP_ORIGIN = {"P"}
SKIP_NAMES = {"WebSearch (integrato)", "WebFetch (integrato)", "Memoria automatica di Claude Code"}
# Voci della base senza indirizzo GitHub: riga del catalogo per nome.
BY_NAME = {"elevenlabs": "ElevenLabs", "figma-mcp": "Figma", "hostinger": "Hostinger", "gyan/ffmpeg": "FFmpeg", "n8n": "n8n MCP integrato"}
# Quando un indirizzo corrisponde a più righe del catalogo, quella giusta per la voce della base.
PREFER = {"anthropics/skills": "document-skills (docx, pdf, pptx, xlsx)"}
OFFICIAL_OWNERS = {"anthropics", "microsoft", "openai", "cloudflare", "supabase", "n8n-io", "remotion-dev", "heygen-com", "browser-use",
                   "astral-sh", "figma", "hostinger", "vercel-labs", "googlechrome", "chromedevtools", "getsentry", "expo", "upstash",
                   "trailofbits", "exa-labs", "firecrawl", "shadcn-ui", "typescript-language-server", "graphify-labs"}
COMMERCIAL = {"MIT", "Apache-2.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "MPL-2.0", "GPL-3.0", "AGPL-3.0", "0BSD", "Unlicense"}
TECH = [("marketplace", "marketplace"), ("mcp", "mcp"), ("programma", "tool"), ("plugin", "plugin"), ("skill", "skill"), ("agent", "agent_pack"), ("modello", "model")]


def key(url: str) -> str:
    u = (url or "").lower().rstrip("/")
    m = re.match(r"https?://github\.com/([^/]+/[^/#?]+)(?:/tree/[^/]+/(.*))?", u)
    if m:
        return m.group(1) + ("/" + m.group(2) if m.group(2) else "")
    return u


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def yes_no(text: str, *words: str) -> str:
    t = text.lower()
    if any(re.search(rf"\bnessun\w* {w}", t) or f"senza {w}" in t for w in words):
        return "no"
    if any(w in t for w in words):
        return "yes"
    return "unknown"


def executes(row: dict, entry: dict) -> dict:
    t = f"{row.get('type', '')} {row.get('weight_and_risks', '')}" if row else ""
    hooks = yes_no(t, "hook") if row else "unknown"
    mcp = "yes" if entry.get("install_mode") == "claude_mcp" or "mcp" in (row.get("type", "").lower() if row else "") else (yes_no(t, "mcp", ".mcp.json") if row else "unknown")
    programs = "yes" if entry.get("program") else (yes_no(t, "script", "programma", "npm", "python") if row else "unknown")
    network = "yes" if entry.get("install_mode") == "claude_mcp" else ("unknown" if not row else yes_no(t, "rete", "remoto", "invia", "scarica"))
    return {"hooks": hooks, "mcp": mcp, "programs": programs, "network": network, "measured": False,
            "note": "Dal catalogo del 2026-12-12 [INF]; si misura sui file al commit fissato (r12 -Step pin)."}


def weight(row: dict) -> dict:
    t = row.get("activation", "") + " " + row.get("weight_and_risks", "") if row else ""
    chars = re.search(r"([\d.]+)\s*caratteri", t)
    skills = re.search(r"(\d+)\s*skill", (row or {}).get("type", ""))
    return {"skills_visible": int(skills.group(1)) if skills else None,
            "description_chars": int(chars.group(1).replace(".", "")) if chars else None, "measured": False}


def license_use(lic: str, choice: dict) -> str:
    if choice.get("license_use"):
        return choice["license_use"]
    return "commercial" if lic in COMMERCIAL else "unknown"


def tier(url: str) -> str:
    owner = key(url).split("/")[0] if "github.com" in (url or "") else ""
    return "ufficiale" if owner in OFFICIAL_OWNERS else ("comunità" if owner else "unknown")


def telemetry(row: dict) -> str:
    t = (row or {}).get("weight_and_risks", "").lower()
    if "telemetria spenta" in t or "senza telemetria" in t:
        return "none"
    if "telemetria" in t:
        return "on"
    return "unknown"


def main() -> int:
    base = json.loads(BASE.read_text(encoding="utf-8"))
    catalog = list(csv.DictReader(CATALOG.open(encoding="utf-8")))
    choices = {r["id"]: r for r in csv.DictReader(CHOICES.open(encoding="utf-8"))}
    by_key: dict = {}
    for i, r in enumerate(catalog):
        by_key.setdefault(key(r["url"]), []).append(i)
    used = set()
    entries = []
    for e in base["entries"]:
        e = {k: v for k, v in e.items() if k not in ("sector", "level", "module", "executes", "weight", "license_use", "telemetry", "trust_tier", "rollout", "catalog_name", "level_note")}
        if e.get("origin_catalog"):
            continue  # voce nuova di un giro precedente: si rifà sotto
        k = key(e["source"].get("url", ""))
        hits = by_key.get(k) or by_key.get("/".join(k.split("/")[:2])) or []
        if e["id"] in BY_NAME:
            hits = [i for i, r in enumerate(catalog) if r["name"] == BY_NAME[e["id"]]]
        if e["id"] in PREFER:
            hits = [i for i in hits if catalog[i]["name"] == PREFER[e["id"]]] or hits
        row = catalog[hits[0]] if hits else None
        if row:
            used.update(hits[:1] if len(hits) > 1 and e["id"] in PREFER else hits)
        ch = choices.get(e["id"], {})
        level = ch.get("level") or (row["level"] if row else "SPECIALISTICO")
        module = ch.get("module") if "module" in ch and ch.get("level") else (row["module"] if row else "")
        e["catalog_name"] = row["name"] if row else None
        e["sector"] = ch.get("sector") or (row["sector"] if row else "programmi-locali")
        e["level"] = level
        if level == "AVANZATO":
            e["module"] = module or "sviluppo"
        e["level_note"] = ch.get("why") or (row["level_note"] if row else "Non è nel catalogo della nuova architettura: resta come scheda specialistica.")
        e["executes"] = executes(row, e)
        e["weight"] = weight(row)
        e["license_use"] = license_use(e.get("license", "unknown"), ch)
        e["telemetry"] = telemetry(row)
        e["trust_tier"] = tier(e["source"].get("url", ""))
        entries.append(e)
    existing = {e["id"] for e in entries}
    for i, r in enumerate(catalog):
        if i in used or r["origin"] in SKIP_ORIGIN or r["name"] in SKIP_NAMES or r["in_base"].startswith("sì"):
            continue
        url = r["url"] if r["url"].startswith("https://") else ""
        rid = (key(url) if "github.com" in url else slug(r["name"])) or slug(r["name"])
        if rid in existing:
            rid = f"{rid}/{slug(r['name'])}"
        if rid in existing:
            continue
        existing.add(rid)
        tt = next((v for w, v in TECH if w in r["type"].lower()), "unknown")
        installable = r["level"] in ROLLOUT
        mode = "reference_only"
        if installable:
            mode = {"mcp": "claude_mcp", "tool": "external_program", "skill": "skill_folder"}.get(tt, "claude_plugin")
        readiness = "escluso" if r["level"] == "ESCLUSO" else (("da_verificare" if mode in ("claude_mcp", "external_program") else "da_importare") if installable else "solo_riferimento")
        reason = {"ESCLUSO": f"Escluso nel catalogo della nuova architettura: {r['level_note']}",
                  "SPECIALISTICO": "Specialistico: solo scheda nel catalogo; si installa quando serve, col sì.",
                  "RIFERIMENTO": "Fonte o riferimento: Plutonio non lo installa."}.get(r["level"], f"Arriva con Plutonio {ROLLOUT.get(r['level'], '')}: fino ad allora resta una scheda.")
        lic = r["license_hint"] if r["license_hint"] != "Proprietaria" else "proprietary"
        e = {
            "id": rid, "name": r["name"], "description": r["what"] or r["name"],
            "source": {"kind": "github" if "github.com" in url and "/tree/" not in url else ("github_subpath" if "github.com" in url else ("website" if url else "unknown")),
                       "url": url or "https://code.claude.com/docs", "commit": "unknown", "checked_at": "unknown"},
            "technical_type": tt, "functional_role": "domain", "category": r["sector"], "requirements": [],
            "compatibility": {"claude_code": "unknown", "with_components": "unknown: si calcola con la verifica della Fase 3 dopo l'importazione"},
            "install_mode": mode, "license": lic or "unknown", "readiness": readiness, "readiness_reason": reason,
            "manual_ref": f"nuova-architettura/02-catalogo-completo.md §3 ({r['sector']}); scheda {r['sheet']}",
            "notes": f"Peso e rischi dal catalogo: {r['weight_and_risks']}",
            "origin_catalog": True, "catalog_name": r["name"], "sector": r["sector"], "level": r["level"],
        }
        if r["level"] == "AVANZATO":
            e["module"] = r["module"] or "sviluppo"
        e["level_note"] = r["level_note"]
        if installable:
            e["rollout"] = ROLLOUT[r["level"]]
        e["executes"] = executes(r, e)
        e["weight"] = weight(r)
        e["license_use"] = license_use(e["license"], {})
        e["telemetry"] = telemetry(r)
        e["trust_tier"] = tier(url)
        entries.append(e)
    ids = [x["id"] for x in entries]
    assert len(ids) == len(set(ids)), "id doppi"
    doc = {"schema_version": "2.0", "generated_at": GENERATED_AT,
           "sources": sorted(set(base["sources"]) | {"nuova-architettura/02-catalogo-completo.md §3 e §5 (2026-12-12)", "execution/data/base-levels.csv (scelte di Valerio, D-58)"}),
           "entries": entries}
    text = json.dumps(doc, ensure_ascii=False, indent=2) + "\n"
    if "--check" in sys.argv:
        same = BASE.read_text(encoding="utf-8") == text
        print("uguale" if same else "diverso")
        return 0 if same else 1
    BASE.write_text(text, encoding="utf-8")
    from collections import Counter
    print(f"{len(entries)} voci; livelli {dict(Counter(x['level'] for x in entries))}; nuove {sum(1 for x in entries if x.get('origin_catalog'))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
