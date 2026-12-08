#!/usr/bin/env python3
"""Verifica che gli esempi validi passino gli schemi e che quelli non validi falliscano.

Uso: python3 execution/validation/validate_schemas.py
Esce con codice 0 solo se tutti i casi danno l'esito atteso.
"""
import json
import pathlib
import sys

from jsonschema import Draft202012Validator, FormatChecker

ROOT = pathlib.Path(__file__).resolve().parents[2] / "architecture" / "schemas"


def main() -> int:
    validators = {}
    for path in ROOT.glob("*.schema.json"):
        schema = json.loads(path.read_text(encoding="utf-8"))
        Draft202012Validator.check_schema(schema)
        validators[path.name.removesuffix(".schema.json")] = Draft202012Validator(
            schema, format_checker=FormatChecker()
        )
    failures = 0
    total = 0
    for kind in ("valid", "invalid"):
        for path in sorted((ROOT / "examples" / kind).glob("*.json")):
            total += 1
            doc = json.loads(path.read_text(encoding="utf-8"))
            if kind == "invalid":
                doc = doc["doc"]
            errors = list(validators[path.name.split(".")[0]].iter_errors(doc))
            ok = (not errors) if kind == "valid" else bool(errors)
            detail = errors[0].message[:90] if errors else ""
            print(f"{'PASS' if ok else 'FAIL'}  {kind:7}  {path.name}  {detail}")
            failures += not ok
    print(f"\n{total - failures}/{total} casi con l'esito atteso")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
