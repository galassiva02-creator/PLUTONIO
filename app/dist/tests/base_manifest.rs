//! T-67 (blueprint 1.2.0 §5, FR-047): manifesto firmato della base. Firma buona letta; firma cambiata, file
//! cambiato, file in più o in meno, chiave diversa da quella attesa e firma di raccolta rifiutati.
use ed25519_dalek::SigningKey;
use plutonio_dist::base_manifest::{create, verify};
use serde_json::{json, Value};

const BASE: &[u8] = include_bytes!("../../core/seed/ecosystem-base.json");
const ROUTING: &[u8] = include_bytes!("../../ecosystem/seed/routing-template.json");

fn key(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

#[test]
fn t67_signed_base_manifest() {
    let files = [("ecosystem-base.json", BASE), ("routing-template.json", ROUTING)];
    let m = create(&files, &key(7), "1.2.0", "2026-12-12T12:00:00Z");
    let fp = m["key"]["fingerprint"].as_str().unwrap().to_string();
    verify(&m, &files, Some(&fp)).unwrap();
    verify(&m, &files, None).unwrap();

    // Schema del manifesto.
    let schema: Value = serde_json::from_str(include_str!("../../../architecture/schemas/base-manifest.schema.json")).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    assert!(v.is_valid(&m), "{:?}", v.iter_errors(&m).map(|e| e.to_string()).collect::<Vec<_>>());

    // Firma cambiata (anche solo un campo del manifesto).
    let mut bad = m.clone();
    bad["plutonio_version"] = json!("9.9.9");
    assert!(verify(&bad, &files, None).unwrap_err().iter().any(|p| p.contains("firma non valida")));
    let mut bad = m.clone();
    let s = bad["signature"].as_str().unwrap().to_string();
    bad["signature"] = json!(format!("A{}", &s[1..]));
    assert!(verify(&bad, &files, None).is_err());

    // File cambiato dopo la firma.
    let mut changed = BASE.to_vec();
    changed[10] ^= 1;
    let err = verify(&m, &[("ecosystem-base.json", &changed), ("routing-template.json", ROUTING)], None).unwrap_err();
    assert!(err.iter().any(|p| p.contains("cambiato dopo la firma")), "{err:?}");

    // File mancante o in più.
    assert!(verify(&m, &[("ecosystem-base.json", BASE)], None).unwrap_err().iter().any(|p| p.contains("manca il file routing-template.json")));
    let extra = [("ecosystem-base.json", BASE), ("routing-template.json", ROUTING), ("altro.json", b"{}" as &[u8])];
    assert!(verify(&m, &extra, None).unwrap_err().iter().any(|p| p.contains("non elencato")));

    // Firmato bene, ma da un'altra chiave.
    let other = create(&files, &key(8), "1.2.0", "2026-12-12T12:00:00Z");
    assert!(verify(&other, &files, Some(&fp)).unwrap_err().iter().any(|p| p.contains("chiave diversa")));

    // Chiave sostituita nel manifesto senza rifirmare.
    let mut swapped = m.clone();
    swapped["key"] = other["key"].clone();
    assert!(verify(&swapped, &files, None).unwrap_err().iter().any(|p| p.contains("firma non valida")));
}
