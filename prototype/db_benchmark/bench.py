#!/usr/bin/env python3
"""Benchmark usa-e-getta di SQLite + FTS5 + grafo nodi/archi (Fase 0, decisione D-04).

Uso: python3 bench.py <cartella_corpus>
Legge i file records_*.json prodotti da import_trial/run_trial.py --all e i SKILL.md del corpus.
Scrive results.json accanto a questo file.
"""
import json
import os
import pathlib
import random
import re
import sqlite3
import statistics
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
corpus = pathlib.Path(sys.argv[1])


def timed(fn, n=200):
    xs = []
    for _ in range(n):
        t = time.perf_counter(); fn(); xs.append((time.perf_counter() - t) * 1000)
    xs.sort()
    return {"median_ms": round(statistics.median(xs), 3), "p95_ms": round(xs[int(len(xs) * 0.95) - 1], 3), "runs": n}


res = {"sqlite_version": sqlite3.sqlite_version}
tmp = tempfile.mkdtemp()
db_path = os.path.join(tmp, "plutonio.sqlite")
db = sqlite3.connect(db_path)
db.executescript("""
PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
CREATE TABLE component(id TEXT PRIMARY KEY, repo TEXT, type TEXT, name TEXT, slug TEXT, description TEXT,
  portability TEXT, license TEXT, state TEXT, parent_id TEXT, has_exec INTEGER, path TEXT, record TEXT);
CREATE INDEX component_filter ON component(type, repo, state);
CREATE INDEX component_parent ON component(parent_id);
CREATE VIRTUAL TABLE component_fts USING fts5(name, description, body, content='', tokenize='unicode61 remove_diacritics 2');
CREATE TABLE edge(id INTEGER PRIMARY KEY, type TEXT, src TEXT, dst TEXT, origin TEXT, confidence REAL);
CREATE INDEX edge_src ON edge(src, type); CREATE INDEX edge_dst ON edge(dst, type);
""")
rows, bodies = [], []
for f in sorted(corpus.glob("records_*.json")):
    data = json.loads(f.read_text(encoding="utf-8"))
    repo = data["import"]["repository_url"].removeprefix("https://github.com/")
    folder = corpus / repo.replace("/", "_")
    for c in data["components"]:
        body = ""
        if c["component_type"] in ("skill", "agent", "command"):
            p = folder / c["source"]["path"]
            if p.is_file():
                body = p.read_text(encoding="utf-8", errors="replace")[:200_000]
        rows.append((c["id"], repo, c["component_type"], c["name"], c["slug"], c["version"]["description"]["value"],
                     c["portability"], c["version"]["license"]["value"], c["state"], c["parent_component_id"],
                     int(bool(c["version"]["executable_surfaces"])), c["source"]["path"], json.dumps(c, ensure_ascii=False)))
        bodies.append(body)
t = time.perf_counter()
with db:
    db.executemany("INSERT OR IGNORE INTO component VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)", rows)
    db.executemany("INSERT INTO component_fts(rowid, name, description, body) SELECT rowid, ?, ?, ? FROM component WHERE id=?",
                   [(r[3], r[5], b, r[0]) for r, b in zip(rows, bodies)])
    db.execute("INSERT INTO edge(type, src, dst, origin, confidence) SELECT 'contains', parent_id, id, 'extracted', 1.0 FROM component WHERE parent_id IS NOT NULL")
res["load"] = {"components": db.execute("SELECT count(*) FROM component").fetchone()[0],
               "indexed_text_mb": round(sum(len(b) for b in bodies) / 1e6, 2),
               "insert_and_index_seconds": round(time.perf_counter() - t, 2),
               "contains_edges": db.execute("SELECT count(*) FROM edge").fetchone()[0]}
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
res["load"]["db_size_mb"] = round(os.path.getsize(db_path) / 1e6, 2)
res["by_type"] = dict(db.execute("SELECT type, count(*) FROM component GROUP BY type"))

Q = "SELECT c.id, c.name, bm25(component_fts, 10.0, 5.0, 1.0) AS s FROM component_fts JOIN component c ON c.rowid = component_fts.rowid WHERE component_fts MATCH ? {flt} ORDER BY s LIMIT 20"
queries = {
    "frase: \"test driven development\"": ('"test driven development"', ""),
    "due termini: security audit": ("security audit", ""),
    "prefisso: debug*": ("debug*", ""),
    "termine comune: code": ("code", ""),
    "con filtri (skill, non ECC): review": ("review", "AND c.type='skill' AND c.repo<>'affaan-m/ECC'"),
    "con filtro rischio (ha superfici eseguibili): hook": ("hook", "AND c.has_exec=1"),
}
res["fts"] = {}
for label, (q, flt) in queries.items():
    sql = Q.format(flt=flt)
    hits = db.execute(sql, (q,)).fetchall()
    res["fts"][label] = {**timed(lambda: db.execute(sql, (q,)).fetchall()), "hits_returned": len(hits), "top": [h[1] for h in hits[:3]]}
res["filter_only"] = timed(lambda: db.execute("SELECT id,name FROM component WHERE type='agent' AND repo='affaan-m/ECC' ORDER BY name LIMIT 50").fetchall())

# Duplicati di base (T-04): stesso slug in repository diversi + similarita' delle descrizioni.
t = time.perf_counter()
same = db.execute("""SELECT slug, group_concat(DISTINCT repo) FROM component WHERE type='skill'
                     GROUP BY slug HAVING count(DISTINCT repo) > 1 ORDER BY count(DISTINCT repo) DESC, slug""").fetchall()
skills = db.execute("SELECT id, repo, name, description FROM component WHERE type='skill' AND length(description) > 40").fetchall()
tok = lambda s: set(w for w in re.findall(r"[a-z]{4,}", s.lower()))
sets = [(r, n, tok(n + " " + d)) for _, r, n, d in skills]
pairs = []
for i in range(len(sets)):
    for j in range(i + 1, len(sets)):
        a, b = sets[i], sets[j]
        if a[0] == b[0]:
            continue
        inter = len(a[2] & b[2])
        if inter >= 6:
            jac = inter / len(a[2] | b[2])
            if jac >= 0.45:
                pairs.append((round(jac, 2), f"{a[0]}:{a[1]}", f"{b[0]}:{b[1]}"))
pairs.sort(reverse=True)
res["duplicates"] = {"skills_compared": len(sets), "seconds": round(time.perf_counter() - t, 2),
                     "same_slug_across_repos": len(same), "same_slug_examples": [list(s) for s in same[:12]],
                     "similar_description_pairs": len(pairs), "similar_examples": pairs[:10],
                     "method": "Jaccard su parole di almeno 4 lettere, soglia 0.45, solo tra repository diversi"}

# Grafo sintetico per misurare le query ricorsive a una scala maggiore del catalogo reale.
random.seed(7)
N, E = 50_000, 200_000
with db:
    db.executemany("INSERT INTO edge(type, src, dst, origin, confidence) VALUES ('depends_on', ?, ?, 'inferred', 0.5)",
                   [(f"n{random.randrange(N)}", f"n{random.randrange(N)}") for _ in range(E)])
REACH = """WITH RECURSIVE r(id, depth) AS (SELECT ?, 0 UNION SELECT e.dst, r.depth + 1 FROM edge e JOIN r ON e.src = r.id
           WHERE e.type = 'depends_on' AND r.depth < ?) SELECT count(DISTINCT id) FROM r"""
res["graph"] = {"synthetic_nodes": N, "synthetic_edges": E}
for depth in (2, 3, 4):
    starts = [f"n{random.randrange(N)}" for _ in range(40)]
    it = iter(starts * 5)
    reach = statistics.median(db.execute(REACH, (s, depth)).fetchone()[0] for s in starts)
    res["graph"][f"reachability_depth_{depth}"] = {**timed(lambda: db.execute(REACH, (next(it), depth)).fetchone(), n=120), "median_nodes_reached": reach}
plugin = db.execute("SELECT id FROM component WHERE type='plugin' AND repo='affaan-m/ECC'").fetchone()[0]
res["graph"]["real_children_of_largest_plugin"] = {**timed(lambda: db.execute("SELECT count(*) FROM edge WHERE src=? AND type='contains'", (plugin,)).fetchone()),
                                                   "children": db.execute("SELECT count(*) FROM edge WHERE src=? AND type='contains'", (plugin,)).fetchone()[0]}
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
res["db_size_with_synthetic_graph_mb"] = round(os.path.getsize(db_path) / 1e6, 2)
(HERE / "results.json").write_text(json.dumps(res, indent=2, ensure_ascii=False))
print(json.dumps(res, indent=1, ensure_ascii=False))
