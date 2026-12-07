#![allow(dead_code)]
use plutonio_import::blobs::BlobStore;
use plutonio_import::inventory::{scan_dir, Inventory};
use plutonio_import::parse::{parse, Parsed, SourceMeta};
use plutonio_import::Limits;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub struct Fixture {
    pub src: tempfile::TempDir,
    pub data: tempfile::TempDir,
    pub store: BlobStore,
    pub inv: Inventory,
    pub parsed: Parsed,
}

pub fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let full = root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, content).unwrap();
    }
}

pub fn meta() -> SourceMeta {
    SourceMeta {
        kind: "local_dir",
        repository_url: None,
        commit_sha: None,
        identity: "test:fixture".into(),
        display_name: "fixture".into(),
        imported_at: "2026-12-07T12:00:00Z".into(),
        hosted_license: None,
    }
}

pub fn import(files: &[(&str, &str)]) -> Fixture {
    import_with(files, meta())
}

pub fn import_with(files: &[(&str, &str)], meta: SourceMeta) -> Fixture {
    let src = tempfile::tempdir().unwrap();
    write(src.path(), files);
    import_dir(src, meta)
}

pub fn import_dir(src: tempfile::TempDir, meta: SourceMeta) -> Fixture {
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let inv = scan_dir(src.path(), &store, &Limits::default(), &AtomicBool::new(false), &|_| {}).unwrap();
    let parsed = parse(&inv, &store, &meta);
    assert_schema(&parsed);
    Fixture { src, data, store, inv, parsed }
}

/// Ogni record prodotto deve rispettare lo schema canonico del componente.
pub fn assert_schema(parsed: &Parsed) {
    let schema: Value = serde_json::from_str(include_str!("../../../../architecture/schemas/component.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for rec in &parsed.records {
        let errors: Vec<String> = validator.iter_errors(rec).map(|e| format!("{e} @ {}", e.instance_path())).collect();
        assert!(errors.is_empty(), "record non conforme: {errors:?}\n{rec:#}");
    }
}

impl Fixture {
    pub fn of_type(&self, ctype: &str) -> Vec<&Value> {
        self.parsed.records.iter().filter(|r| r["component_type"] == ctype).collect()
    }
    pub fn named(&self, ctype: &str, name: &str) -> &Value {
        self.parsed
            .records
            .iter()
            .find(|r| r["component_type"] == ctype && r["name"] == name)
            .unwrap_or_else(|| panic!("manca {ctype} «{name}»; presenti: {:?}", self.names()))
    }
    pub fn names(&self) -> Vec<String> {
        self.parsed.records.iter().map(|r| format!("{}:{}", r["component_type"].as_str().unwrap(), r["name"].as_str().unwrap())).collect()
    }
    pub fn rules(&self) -> Vec<&str> {
        self.parsed.findings.iter().map(|f| f.rule).collect()
    }
    pub fn has_finding(&self, rule: &str, path: &str) -> bool {
        self.parsed.findings.iter().any(|f| f.rule == rule && f.path.as_deref() == Some(path))
    }
}

pub const SKILL: &str = "---\nname: review\ndescription: Reviews a pull request for style and test coverage.\n---\n\nReview the changed files. Report style problems first.\n";
pub const MIT: &str = "MIT License\n\nCopyright (c) 2026 Example\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";
