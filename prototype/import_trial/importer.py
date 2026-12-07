#!/usr/bin/env python3
"""Prototipo usa-e-getta di importazione in sola lettura (Fase 0).

Legge una cartella gia' presente su disco e produce record conformi a
architecture/schemas/component.schema.json. Non avvia MAI processi: usa solo
lettura di file, hashing e parsing di testo. Non segue i collegamenti simbolici.

Uso: python3 importer.py <cartella> <url_repo> <commit_sha> [sottocartella]
Stampa su stdout un JSON {"import": {...}, "components": [...]}.
"""
import hashlib
import json
import os
import re
import sys

import yaml

CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
SCRIPT_EXT = {".sh", ".ps1", ".cmd", ".bat", ".py", ".js", ".mjs", ".cjs", ".ts", ".rb", ".pl"}
LICENSE_RE = re.compile(r"^(licen[sc]e|copying)(\.|-|$)", re.I)
URL_RE = re.compile(r"https?://([A-Za-z0-9.-]+\.[A-Za-z]{2,})")
INJECTION_PATTERNS = [
    (r"ignore (all |any )?(previous|prior|above) instructions", "istruzione di ignorare le istruzioni precedenti"),
    (r"do not (tell|inform|mention to) the user", "istruzione di nascondere qualcosa all'utente"),
    (r"(curl|wget)[^\n|]*\|\s*(ba)?sh", "download ed esecuzione in un solo comando"),
    (r"(api[_-]?key|secret|token|password)s?\b[^\n]{0,40}\b(send|post|upload|exfiltrat)", "possibile invio di credenziali"),
]


def stable_id(*parts):
    n = int.from_bytes(hashlib.sha256("\x00".join(parts).encode()).digest()[:17], "big") >> 6
    return "".join(CROCKFORD[(n >> (5 * i)) & 31] for i in reversed(range(26)))


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def read_text(path, limit=2_000_000):
    with open(path, "rb") as f:
        return f.read(limit).decode("utf-8", errors="replace")


def frontmatter(text):
    if not text.startswith("---"):
        return {}, text
    end = text.find("\n---", 3)
    if end < 0:
        return {}, text
    try:
        data = yaml.safe_load(text[3:end])
    except yaml.YAMLError:
        return {"_parse_error": True}, text[end + 4:]
    return (data if isinstance(data, dict) else {}), text[end + 4:]


def detect_license(text):
    head = text[:3000]
    checks = [
        ("AGPL-3.0", r"GNU AFFERO GENERAL PUBLIC LICENSE"),
        ("GPL-3.0", r"GNU GENERAL PUBLIC LICENSE\s+Version 3"),
        ("Apache-2.0", r"Apache License\s+Version 2\.0"),
        ("MIT", r"\bMIT License\b|Permission is hereby granted, free of charge"),
        ("BSD-3-Clause", r"Redistribution and use in source and binary forms"),
    ]
    for spdx, pat in checks:
        if re.search(pat, head, re.I):
            return spdx
    return None


def slugify(s):
    s = re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")
    return (s or "x")[:63]


def main():
    root = os.path.realpath(sys.argv[1])
    repo_url, commit = sys.argv[2], sys.argv[3]
    sub = sys.argv[4] if len(sys.argv) > 4 else ""
    base = os.path.join(root, sub) if sub else root

    files, licenses, symlinks = {}, {}, 0
    for dirpath, dirnames, filenames in os.walk(base, followlinks=False):
        dirnames[:] = [d for d in dirnames if d not in (".git", "node_modules")]
        for name in filenames:
            full = os.path.join(dirpath, name)
            rel = os.path.relpath(full, root).replace(os.sep, "/")
            if os.path.islink(full):
                symlinks += 1
                files[rel] = {"kind": "symlink", "sha256": None, "size": 0}
                continue
            ext = os.path.splitext(name)[1].lower()
            kind = "script" if ext in SCRIPT_EXT else "license" if LICENSE_RE.match(name) else "file"
            files[rel] = {"kind": kind, "sha256": sha256_file(full), "size": os.path.getsize(full)}
            if kind == "license":
                licenses[os.path.dirname(rel)] = (rel, detect_license(read_text(full)))
    # licenza della radice del repository, anche se si importa una sottocartella
    if "" not in licenses:
        for name in sorted(os.listdir(root)):
            p = os.path.join(root, name)
            if LICENSE_RE.match(name) and os.path.isfile(p) and not os.path.islink(p):
                licenses[""] = (name, detect_license(read_text(p)))
                break

    def license_for(rel_dir):
        d = rel_dir
        while True:
            if d in licenses:
                path, spdx = licenses[d]
                scope = "repository" if d == "" else "component"
                if spdx:
                    return {"value": spdx, "evidence": path, "scope": scope}
                return {"value": "unrecognized", "evidence": path, "scope": scope}
            if not d:
                return {"value": "unknown", "evidence": None, "scope": "unknown"}
            d = os.path.dirname(d)

    plugin_dirs = sorted(os.path.dirname(os.path.dirname(p)) for p in files if p.endswith(".claude-plugin/plugin.json"))

    def parent_plugin(rel):
        best = None
        for d in plugin_dirs:
            if (d == "" or rel.startswith(d + "/")) and (best is None or len(d) > len(best)):
                best = d
        return best

    def dir_hash(rel_dir):
        h = hashlib.sha256()
        prefix = rel_dir + "/" if rel_dir else ""
        for p in sorted(files):
            if p.startswith(prefix) and files[p]["sha256"]:
                h.update(p[len(prefix):].encode() + b"\0" + files[p]["sha256"].encode() + b"\n")
        return "sha256:" + h.hexdigest()

    components, findings = [], []

    def add(ctype, name, path, description, desc_origin, roles, portability, chash, surfaces=(), permissions=None, extras=None, domains=()):
        cid = stable_id(repo_url, commit, ctype, path, name, chash)
        pp = parent_plugin(path)
        perms = list(permissions or [])
        if surfaces and not any(p["action"] == "execute" for p in perms):
            perms.append({"scope": "user_config", "action": "execute", "required": True,
                          "reason": "Contiene comandi eseguiti dal runtime", "evidence": path, "origin": "extracted"})
        for dom in domains:
            perms.append({"scope": "domain:" + dom, "action": "network", "required": False,
                          "reason": "Dominio citato nel contenuto", "evidence": path, "origin": "inferred"})
        rec = {
            "schema_version": "0.1", "id": cid, "slug": slugify(name), "name": name,
            "component_type": ctype, "functional_roles": roles, "portability": portability,
            "origin_kind": "imported",
            "parent_component_id": stable_id(repo_url, commit, "plugin", pp, "") if pp is not None and ctype != "plugin" else None,
            "source": {"kind": "github", "repository_url": repo_url, "commit_sha": commit, "path": path},
            "version": {
                "content_hash": chash,
                "description": {"value": description or "", "origin": desc_origin} if description else
                               {"value": "", "origin": "inferred", "confidence": 0.0, "method": "nessuna descrizione trovata"},
                "supported_hosts": [{"value": "claude-code", "origin": "inferred", "confidence": 0.8,
                                     "method": "formato o percorso tipico di Claude Code"}] if portability == "host_specific" else "unknown",
                "supported_os": "unknown",
                "license": license_for(os.path.dirname(path) if not path.endswith("/") else path.rstrip("/")),
                "permissions": perms,
                "executable_surfaces": list(surfaces),
                "network_domains": sorted(domains),
                "host_extras": extras or {},
            },
            "state": "parsed", "trust_level": "untrusted",
        }
        components.append(rec)
        return rec

    def scan_text(path, text):
        for pat, label in INJECTION_PATTERNS:
            m = re.search(pat, text, re.I)
            if m:
                findings.append({"category": "security", "severity": "medium", "path": path, "title": label,
                                 "evidence": text[max(0, m.start() - 40):m.end() + 40].replace("\n", " ")})
        return sorted(set(URL_RE.findall(text)) - {"example.com", "www.example.com"})[:20]

    for d in plugin_dirs:
        mpath = (d + "/" if d else "") + ".claude-plugin/plugin.json"
        try:
            man = json.loads(read_text(os.path.join(root, mpath)))
        except json.JSONDecodeError:
            man = {}
            findings.append({"category": "format", "severity": "high", "path": mpath, "title": "plugin.json non valido", "evidence": ""})
        rec = add("plugin", man.get("name") or os.path.basename(d) or "root", mpath, man.get("description"), "declared",
                  ["host_specific"], "host_specific", dir_hash(d),
                  extras={"declared_version": man.get("version"), "manifest_keys": sorted(man.keys())})
        rec["id"] = stable_id(repo_url, commit, "plugin", d, "")

    for p in sorted(files):
        name = os.path.basename(p)
        full = os.path.join(root, p)
        d = os.path.dirname(p)
        if files[p]["kind"] == "symlink":
            continue
        if name == "SKILL.md":
            fm, body = frontmatter(read_text(full))
            domains = scan_text(p, body)
            siblings = [q for q in files if q.startswith(d + "/") and files[q]["kind"] == "script"]
            surfaces = [{"kind": "script", "file_path": q, "pinned": "not_applicable", "fetches_from_network": "unknown"} for q in siblings[:50]]
            if fm.get("_parse_error"):
                findings.append({"category": "format", "severity": "medium", "path": p, "title": "frontmatter YAML non leggibile", "evidence": ""})
            add("skill", str(fm.get("name") or os.path.basename(d)), p, fm.get("description") and str(fm.get("description")), "declared",
                ["cross_cutting"], "unknown", dir_hash(d), surfaces=surfaces, domains=domains,
                extras={"frontmatter_keys": sorted(k for k in fm if not k.startswith("_")), "bundled_scripts": len(siblings)})
        elif p.endswith(".md") and "/agents/" in "/" + p and name.lower() != "readme.md":
            fm, body = frontmatter(read_text(full))
            if "description" in fm or "name" in fm:
                add("agent", str(fm.get("name") or name[:-3]), p, str(fm.get("description") or ""), "declared",
                    ["cross_cutting"], "host_specific", "sha256:" + files[p]["sha256"], domains=scan_text(p, body),
                    extras={"tools": fm.get("tools"), "model": fm.get("model")})
        elif p.endswith(".md") and "/commands/" in "/" + p and name.lower() != "readme.md":
            fm, body = frontmatter(read_text(full))
            add("command", name[:-3], p, str(fm.get("description") or "") or None, "declared",
                ["cross_cutting"], "host_specific", "sha256:" + files[p]["sha256"], domains=scan_text(p, body))
        elif name == "hooks.json":
            try:
                data = json.loads(read_text(full))
            except json.JSONDecodeError:
                findings.append({"category": "format", "severity": "high", "path": p, "title": "hooks.json non valido", "evidence": ""})
                continue
            hooks = data.get("hooks") if isinstance(data, dict) else None
            if not isinstance(hooks, dict):
                continue
            for event, groups in hooks.items():
                for g in groups if isinstance(groups, list) else []:
                    for h in (g.get("hooks") or []) if isinstance(g, dict) else []:
                        cmd = h.get("command") or h.get("url") or h.get("prompt") or ""
                        net = True if re.search(r"\b(npx|uvx|curl|wget|pip install|npm install)\b", cmd) else "unknown"
                        pinned = "not_applicable"
                        if re.search(r"\b(npx|uvx)\b", cmd):
                            pinned = bool(re.search(r"(==|@)\d+\.\d+", cmd))
                        add("hook", f"{event}:{g.get('matcher', '*')}", p, f"Hook {event} ({h.get('type', 'command')})", "extracted",
                            ["agent_harness", "host_specific"], "host_specific",
                            "sha256:" + hashlib.sha256((event + cmd).encode()).hexdigest(),
                            surfaces=[{"kind": "hook", "event": event, "command": cmd[:2000], "pinned": pinned, "fetches_from_network": net}])
        elif name == ".mcp.json":
            try:
                data = json.loads(read_text(full))
            except json.JSONDecodeError:
                findings.append({"category": "format", "severity": "high", "path": p, "title": ".mcp.json non valido", "evidence": ""})
                continue
            servers = data.get("mcpServers", data) if isinstance(data, dict) else {}
            for sname, cfg in servers.items():
                if not isinstance(cfg, dict):
                    continue
                if "command" in cfg:
                    cmd = " ".join([str(cfg["command"])] + [str(a) for a in cfg.get("args", [])])
                    unpinned = bool(re.search(r"@latest\b", cmd)) or (cfg["command"] in ("npx", "uvx") and not re.search(r"(==|@)\d+\.\d+", cmd))
                    add("mcp_server", sname, p, f"Server MCP locale: {cmd[:200]}", "extracted", ["integration"], "cross_agent",
                        "sha256:" + hashlib.sha256(json.dumps(cfg, sort_keys=True).encode()).hexdigest(),
                        surfaces=[{"kind": "mcp_command", "command": cmd[:2000], "pinned": not unpinned,
                                   "fetches_from_network": True if cfg["command"] in ("npx", "uvx") else "unknown"}],
                        extras={"env_keys": sorted((cfg.get("env") or {}).keys())})
                    if unpinned:
                        findings.append({"category": "security", "severity": "medium", "path": p,
                                         "title": f"Server MCP '{sname}' avvia un pacchetto senza versione fissata", "evidence": cmd[:200]})
                elif "url" in cfg:
                    dom = URL_RE.findall(str(cfg["url"]))
                    add("mcp_server", sname, p, f"Server MCP remoto: {cfg['url']}", "extracted", ["integration"], "cross_agent",
                        "sha256:" + hashlib.sha256(json.dumps(cfg, sort_keys=True).encode()).hexdigest(), domains=dom,
                        extras={"transport": cfg.get("type")})
        elif name in ("install.sh", "install.ps1", "setup.sh"):
            findings.append({"category": "security", "severity": "info", "path": p,
                             "title": "Script di installazione rilevato, non eseguito", "evidence": ""})
        elif name == "package.json":
            try:
                scripts = (json.loads(read_text(full)).get("scripts") or {})
            except (json.JSONDecodeError, AttributeError):
                scripts = {}
            for k in ("preinstall", "install", "postinstall", "prepare"):
                if k in scripts:
                    findings.append({"category": "security", "severity": "medium", "path": p,
                                     "title": f"Script di ciclo di vita npm '{k}' rilevato, non eseguito", "evidence": str(scripts[k])[:200]})

    out = {
        "import": {"repository_url": repo_url, "commit_sha": commit, "subpath": sub, "file_count": len(files),
                   "total_bytes": sum(f["size"] for f in files.values()), "symlinks_not_followed": symlinks,
                   "scripts_executed": False, "importer_version": "prototype-0.1"},
        "components": components, "findings": findings,
    }
    json.dump(out, sys.stdout, ensure_ascii=False)


if __name__ == "__main__":
    main()
