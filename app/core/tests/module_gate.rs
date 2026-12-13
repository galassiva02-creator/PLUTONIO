//! 1.6.0 (D-62): le voci Avanzate dei passi 1.6 e successivi non entrano con la configurazione standard né con
//! «Ripara»: arrivano con i moduli. Le voci Avanzate già previste prima (1.4.0) seguono le regole di prima.
use plutonio_core::consent::entry_gate;
use serde_json::json;

#[test]
fn avanzate_della_1_6_solo_dai_moduli() {
    let e = json!({"level": "AVANZATO", "rollout": "1.6.0", "install_mode": "connector"});
    assert_eq!(entry_gate(&e, "1.6.0").map(|g| g.0), Some("module"));
    assert_eq!(entry_gate(&e, "1.7.0").map(|g| g.0), Some("module"));
    let old = json!({"level": "AVANZATO", "rollout": "1.4.0", "install_mode": "connector"});
    assert_eq!(entry_gate(&old, "1.6.0"), None);
    let std = json!({"level": "STANDARD", "rollout": "1.6.0", "install_mode": "connector"});
    assert_eq!(entry_gate(&std, "1.6.0"), None);
    assert_eq!(entry_gate(&std, "1.5.0").map(|g| g.0), Some("rollout"));
}
