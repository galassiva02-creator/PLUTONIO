#![allow(dead_code)]
use plutonio_audit::{audit, plugin_dir, FileIn, FindingIn, Input, Report, Source};
use plutonio_import::blobs::BlobStore;
use plutonio_import::inventory::{scan_dir, Inventory};
use plutonio_import::parse::{parse, Parsed, SourceMeta};
use plutonio_import::Limits;
use serde_json::Value;
use std::fs;
use std::sync::atomic::AtomicBool;

pub struct Fixture {
    pub _src: tempfile::TempDir,
    pub _data: tempfile::TempDir,
    pub store: BlobStore,
    pub inv: Inventory,
    pub parsed: Parsed,
    pub repo_license: Option<String>,
}

impl Source for Fixture {
    fn exists(&self, path: &str) -> bool {
        match path.strip_suffix('/') {
            Some(dir) => self.inv.files_under(dir).next().is_some(),
            None => self.inv.file(path).is_some(),
        }
    }
    fn text(&self, path: &str) -> Option<String> {
        let e = self.inv.file(path)?;
        if !e.stored || !e.is_text {
            return None;
        }
        self.store.read_text(e.hash.as_deref()?, 1 << 20).ok()
    }
}

pub fn import(files: &[(&str, &str)]) -> Fixture {
    let src = tempfile::tempdir().unwrap();
    for (path, content) in files {
        let full = src.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let inv = scan_dir(src.path(), &store, &Limits::default(), &AtomicBool::new(false), &|_| {}).unwrap();
    let meta = SourceMeta {
        kind: "local_dir",
        repository_url: None,
        commit_sha: None,
        identity: "test:audit".into(),
        display_name: "audit".into(),
        imported_at: "2026-12-07T12:00:00Z".into(),
        hosted_license: None,
    };
    let parsed = parse(&inv, &store, &meta);
    let repo_license = parsed.licenses.iter().find(|l| l.scope == "repository").map(|l| l.value.clone());
    Fixture { _src: src, _data: data, store, inv, parsed, repo_license }
}

impl Fixture {
    pub fn record(&self, ctype: &str, name: &str) -> &Value {
        self.parsed.records.iter().find(|r| r["component_type"] == ctype && r["name"].as_str().unwrap().starts_with(name)).unwrap_or_else(|| {
            let names: Vec<String> = self.parsed.records.iter().map(|r| format!("{}:{}", r["component_type"], r["name"])).collect();
            panic!("manca {ctype} «{name}»: {names:?}")
        })
    }

    pub fn audit_record(&self, rec: &Value) -> Report {
        self.audit_record_with_status(rec, "open")
    }

    pub fn audit_record_with_status(&self, rec: &Value, status: &str) -> Report {
        let root = rec["parent_component_id"].as_str().and_then(|p| self.parsed.records.iter().find(|r| r["id"] == p)).map(plugin_dir);
        let root = if rec["component_type"] == "plugin" { Some(plugin_dir(rec)) } else { root };
        let id = rec["id"].as_str().unwrap();
        let findings: Vec<FindingIn> = self
            .parsed
            .findings
            .iter()
            .filter(|f| f.component_id.as_deref() == Some(id))
            .enumerate()
            .map(|(i, f)| FindingIn {
                id: format!("01JF3F{:020}", i),
                rule: f.rule.to_string(),
                severity: f.severity.to_string(),
                path: f.path.clone(),
                line: f.line,
                excerpt: f.excerpt.clone(),
                status: status.into(),
                message: f.message.clone(),
            })
            .collect();
        let files: Vec<FileIn> = self.parsed.files.get(id).into_iter().flatten().map(|f| FileIn { path: f.path.clone(), role: f.role.to_string() }).collect();
        audit(&Input {
            version_id: id,
            content_hash: rec["version"]["content_hash"].as_str().unwrap(),
            record: rec,
            plugin_root: root.as_deref(),
            repository_license: self.repo_license.as_deref(),
            findings: &findings,
            files: &files,
            source: self,
        })
    }

    pub fn audit(&self, ctype: &str, name: &str) -> Report {
        self.audit_record(self.record(ctype, name))
    }
}

/// Regole che hanno prodotto un motivo, con il loro effetto.
pub fn rules(r: &Report) -> Vec<(String, String)> {
    r.reasons.iter().map(|x| (x.rule.to_string(), serde_json::to_value(x.effect).unwrap().as_str().unwrap().to_string())).collect()
}

pub fn has(r: &Report, rule: &str, effect: &str) -> bool {
    rules(r).iter().any(|(a, b)| a == rule && b == effect)
}

pub fn lacks(r: &Report, rule: &str) -> bool {
    r.checks_performed.contains(&rule) && !r.reasons.iter().any(|x| x.rule == rule && serde_json::to_value(x.effect).unwrap() != "info")
}

pub fn schema_ok(r: &Report, rec: &Value) {
    let schema: Value = serde_json::from_str(include_str!("../../../../architecture/schemas/audit-result.schema.json")).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    let doc = r.to_json("01JF3AAAAAAAAAAAAAAAAAAAAA", "01JF3BBBBBBBBBBBBBBBBBBBBB", "01JF3CCCCCCCCCCCCCCCCCCCCC", "01JF3DDDDDDDDDDDDDDDDDDDDD", rec["version"]["content_hash"].as_str().unwrap(), "2026-12-07T12:00:00Z");
    let errors: Vec<String> = v.iter_errors(&doc).map(|e| format!("{e} @ {}", e.instance_path())).collect();
    assert!(errors.is_empty(), "esito non conforme allo schema: {errors:?}\n{doc:#}");
}
