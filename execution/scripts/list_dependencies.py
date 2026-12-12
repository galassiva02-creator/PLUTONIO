#!/usr/bin/env python3
"""Rigenera docs/dependencies.md da `cargo metadata` (licenze come dichiarate dai pacchetti).

Uso: python3 execution/scripts/list_dependencies.py
"""
import collections
import datetime
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[2]
PURPOSE = {
    "rusqlite": "SQLite incluso (bundled), accesso al database",
    "serde": "serializzazione dei dati",
    "serde_json": "JSON",
    "sha2": "hash SHA-256",
    "ulid": "identificatori ULID",
    "regex": "modelli per il mascheramento dei segreti",
    "jsonschema": "validazione dei record con gli schemi JSON (senza funzioni di rete)",
    "tempfile": "cartelle temporanee nelle prove (solo sviluppo)",
    "tauri": "finestra desktop (solo crate plutonio-desktop)",
    "tauri-build": "preparazione della build di Tauri (solo crate plutonio-desktop)",
    "saphyr": "lettura delle intestazioni YAML (solo plutonio-import)",
    "zip": "lettura degli archivi .zip, solo decompressione deflate (plutonio-import; nelle prove anche scrittura)",
    "ureq": "richieste HTTPS in sola lettura verso GitHub (solo plutonio-fetch)",
    "fastembed": "vettori del modello locale per la ricerca per significato, senza funzioni di rete (solo plutonio-embed, Fase 7)",
    "ort": "ONNX Runtime caricato a runtime dalla libreria ufficiale di Microsoft (solo plutonio-embed, Fase 7)",
    "parking_lot": "lucchetto equo (FairMutex): le richieste dell'interfaccia aspettano in fila (solo plutonio-desktop, dalla 1.0.2)",
    "ed25519-dalek": "firma Ed25519 delle raccolte, versione 3.0.0 (solo plutonio-dist, Fase 8)",
    "base64": "chiavi e firme in base64, versione 0.23.1 (solo plutonio-dist, Fase 8; le altre versioni arrivano con altri pacchetti)",
    "getrandom": "numeri casuali del sistema per la chiave di firma, versione 0.3.4 (solo plutonio-dist, Fase 8; le altre versioni arrivano con altri pacchetti)",
    "windows-sys": "protezione dati di Windows (DPAPI) per la chiave di firma, versione 0.61.2 (solo plutonio-keyprotect su Windows, Fase 8; le altre versioni arrivano con altri pacchetti)",
}


def main() -> None:
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1"], cwd=ROOT / "app", stderr=subprocess.DEVNULL))
    pkgs = sorted((p for p in meta["packages"] if p["source"]), key=lambda p: (p["name"], p["version"]))
    own = [p for p in meta["packages"] if not p["source"]]
    direct = {d["name"] for p in own for d in p["dependencies"]}
    today = datetime.date.today().isoformat()
    out = [
        "# Dipendenze dell'app — PLUTONIO", "",
        f"**Rilevate il {today}** con `python3 execution/scripts/list_dependencies.py` (usa `cargo metadata` su `app/`). "
        "Licenze come dichiarate dai pacchetti su crates.io; non verificate file per file. Versioni fissate in `app/Cargo.lock`.",
        "", "## Dirette", "", "| Pacchetto | Versione | Licenza dichiarata | A che cosa serve |", "|---|---|---|---|",
    ]
    for p in pkgs:
        if p["name"] in direct:
            out.append(f"| {p['name']} | {p['version']} | {p.get('license') or 'unknown'} | {PURPOSE.get(p['name'], 'da documentare')} |")
    counts = collections.Counter(p.get("license") or "unknown" for p in pkgs)
    out += ["", "## Tutte (dirette e indirette)", "", f"{len(pkgs)} pacchetti, compresi quelli usati solo su altri sistemi operativi o solo nelle prove.", "",
            "| Licenza dichiarata | Pacchetti |", "|---|---|"]
    out += [f"| {k} | {v} |" for k, v in counts.most_common()]
    weak = [f"{p['name']} {p['version']}" for p in pkgs if "MPL" in (p.get("license") or "")]
    out += ["", "Quasi tutte permissive (MIT, Apache, BSD e simili). Dove compare LGPL è solo un'alternativa a MIT/Apache, a scelta di chi usa il pacchetto.",
            "", f"**Licenza MPL-2.0** (copyleft debole, a livello di singolo file): {', '.join(weak) or 'nessun pacchetto'}. "
            "Arrivano con Tauri. Lettura di Claude, non parere legale: si possono usare in un'app non open source; l'obbligo riguarda la "
            "pubblicazione delle modifiche fatte ai loro file, e Plutonio non li modifica. Da riconsiderare prima di distribuire l'app ad altri.",
            "", "SQLite, incluso tramite `libsqlite3-sys`, è di pubblico dominio secondo il suo autore (inferenza dalla documentazione di SQLite, non riverificata).",
            "", "## Elenco completo", "", "```"]
    out += [f"{p['name']} {p['version']} | {p.get('license') or 'unknown'}" for p in pkgs]
    out += ["```", ""]
    (ROOT / "docs" / "dependencies.md").write_text("\n".join(out), encoding="utf-8")
    print(f"{len(pkgs)} pacchetti, {len(direct)} diretti")


if __name__ == "__main__":
    main()
