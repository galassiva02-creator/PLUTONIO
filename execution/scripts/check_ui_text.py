#!/usr/bin/env python3
"""Controlla i testi dell'interfaccia di Plutonio (docs/ui-text-guide.md).

Estrae da app/ui/src i testi che la persona vede (stringhe con parole italiane e testo tra i tag JSX)
e segnala le parole tecniche vietate dal glossario e alcuni errori di grammatica comuni.
Uscita 0 se non ci sono problemi, 1 altrimenti. Nessuna rete, nessuna scrittura.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
UI = ROOT / "app" / "ui" / "src"

# Parole tecniche da non mostrare (glossario). Confronto su parola intera, senza maiuscole.
BANNED = {
    "host": "programma", "runtime": "programma", "manifest": "file di descrizione", "workflow": "procedura",
    "commit": "versione esatta", "backup": "copia di sicurezza", "scope": "per tutti i progetti / solo per questo progetto",
    "marketplace": "elenco di plugin", "finding": "segnalazione", "payload": "contenuto", "stale": "da rifare",
    "sha256": "impronta", "hash": "impronta", "adapter": "collegamento", "agent": "agente", "agents": "agenti",
    "sorgente": "fonte", "sorgenti": "fonti", "health": "controllo di funzionamento", "slug": "nome",
}
# Errori comuni.
GRAMMAR = [
    (r"\bperchè\b", "perché"), (r"\bpoichè\b", "poiché"), (r"\bpò\b", "po'"), (r"\bqual'è\b", "qual è"),
    (r"\bun'altro\b", "un altro"), (r"\bun'(?=[bcdfglmnpqrstvz])", "un (davanti a consonante)"), (r"\bE'\s", "È"),
    (r"\be'\s", "è"), (r"\bpiu\b", "più"), (r"\bgia\b", "già"), (r"\bcosi\b", "così"), (r"\.\.\.", "…"), (r"  +", "uno spazio solo"),
    (r"\bse stess", "sé stesso"),
]
ALLOWED_CONTEXT = [
    # Nomi propri o parti di un nome proprio che contengono parole del glossario.
    "Claude Code", "Registro attività",
]

STRING = re.compile(r"\"((?:[^\"\\\n]|\\.)*)\"|`((?:[^`\\]|\\.)*)`|'((?:[^'\\\n]|\\.)*)'")
JSX_TEXT = re.compile(r">([^<>{}]*[A-Za-zÀ-ú][^<>{}]*)<")
ITALIAN = re.compile(r"[a-zà-ú]{3,} [a-zà-ú]|[àèéìòù]")
SKIP_LINE = re.compile(r"^\s*(import |export \{|//|\*|/\*)")
CODE_ARG = re.compile(r"(call|className|data-testid|key|id|htmlFor|type|role|href|aria-controls|name|testid|go)\s*[(=:]\s*\{?\s*$")


def texts(path: pathlib.Path):
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if SKIP_LINE.match(line):
            continue
        for m in STRING.finditer(line):
            s = next(g for g in m.groups() if g is not None)
            before = line[: m.start()]
            if CODE_ARG.search(before):
                continue
            if ITALIAN.search(s):
                yield n, re.sub(r"\$\{[^}]*\}", "…", s)
        if path.suffix == ".tsx":
            for m in JSX_TEXT.finditer(line):
                s = m.group(1).strip()
                if s and ITALIAN.search(s.lower()):
                    yield n, s


def check(text: str):
    probs = []
    clean = text
    for a in ALLOWED_CONTEXT:
        clean = clean.replace(a, "")
    for word, fix in BANNED.items():
        if re.search(rf"(?<![\w/.-]){re.escape(word)}(?![\w/-])", clean, re.IGNORECASE):
            probs.append(f"«{word}» → {fix}")
    for pat, fix in GRAMMAR:
        if re.search(pat, text):
            probs.append(f"grammatica: {fix}")
    return probs


RUST_STR = re.compile(r'"((?:[^"\\\n]|\\.)*)"')


def rust_texts(path: pathlib.Path):
    """Messaggi per la persona nel codice Rust: stringhe con frasi italiane, fuori da commenti e prove."""
    in_tests = False
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if "#[cfg(test)]" in line:
            in_tests = True
        if in_tests or line.lstrip().startswith("//"):
            continue
        for m in RUST_STR.finditer(line):
            s = m.group(1)
            if ITALIAN.search(s) and " " in s and not re.search(r"\b(SELECT|INSERT|UPDATE|CREATE|DELETE|WHERE)\b", s):
                yield n, s


def main() -> int:
    total = 0
    if "--rust" in sys.argv:
        files = sorted(p for p in (ROOT / "app").glob("*/src/**/*.rs") if "/tests/" not in str(p) and "/examples/" not in str(p))
        for f in files:
            for n, s in rust_texts(f):
                for p in check(s):
                    total += 1
                    print(f"{f.relative_to(ROOT)}:{n}: {p}  ← {s[:90]}")
        print(f"{total} problemi nei messaggi di {len(files)} file Rust")
        return 1 if total else 0
    files = sorted(list(UI.rglob("*.ts")) + list(UI.rglob("*.tsx")))
    for f in files:
        if f.name in ("api.ts", "types.ts", "main.tsx"):
            continue
        for n, s in texts(f):
            for p in check(s):
                total += 1
                print(f"{f.relative_to(ROOT)}:{n}: {p}  ← {s[:90]}")
    print(f"{total} problemi in {len(files)} file")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
