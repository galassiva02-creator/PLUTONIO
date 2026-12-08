//! `claude` finto per le prove: annota argomenti, ambiente, cartella e input, e risponde
//! secondo il file `mode` accanto a sé. Non chiama nessun modello.
#![allow(dead_code)]
#![cfg(unix)]
use std::path::{Path, PathBuf};

pub const FAKE: &str = r#"#!/bin/sh
D="$(dirname "$0")"
case "$1" in
  -v) cat "$D/version"; exit 0;;
  auth) cat "$D/auth"; exit "$(cat "$D/auth_exit")";;
esac
printf '%s\n' "$@" > "$D/argv"
pwd > "$D/cwd"
ls -A > "$D/cwd_list"
env > "$D/env"
cat > "$D/stdin"
case "$(cat "$D/mode")" in
  ok) printf '%s' '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":{"kind":"ready"},"total_cost_usd":0.0123}';;
  noschema) printf '%s' '{"type":"result","subtype":"success","is_error":false,"result":"Non posso aiutare con questo."}';;
  notlogged) printf '%s' '{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}';;
  garbage) echo "Error: something"; exit 3;;
  sleep) sleep 20;;
  stream) printf '%s\n' '{"type":"system","subtype":"init","tools":[]}' '{"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":500,"error_status":529,"error":"overloaded"}' '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":{"kind":"ready"},"total_cost_usd":0.0123}';;
  slowheaders) printf '%s\n' '{"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":500,"error_status":null,"no_response":{"waited_ms":60000,"retry_wait_ms":60000},"error":"unknown"}' '{"type":"system","subtype":"api_retry","attempt":2,"max_retries":10,"retry_delay_ms":500,"error_status":null,"no_response":{"waited_ms":60000,"retry_wait_ms":60000},"error":"unknown"}'; sleep 3; printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":{"kind":"ready"},"total_cost_usd":0.0123}';;
  offline) printf '%s\n' '{"type":"system","subtype":"init","tools":[]}' '{"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":600,"error_status":null,"error":"unknown"}'; sleep 1; printf '%s\n' '{"type":"system","subtype":"api_retry","attempt":2,"max_retries":10,"retry_delay_ms":1200,"error_status":null,"error":"unknown"}'; sleep 20;;
esac
"#;

pub struct Fake {
    pub dir: tempfile::TempDir,
}

impl Fake {
    pub fn new(mode: &str) -> Fake {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("claude");
        std::fs::write(&exe, FAKE).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let f = Fake { dir };
        f.set("mode", mode);
        f.set("version", "2.1.337 (Claude Code)\n");
        f.set("auth", r#"{"loggedIn":true,"authMethod":"claude.ai","email":"non-letta@example.com"}"#);
        f.set("auth_exit", "0");
        std::fs::create_dir(f.work()).unwrap();
        f
    }
    pub fn set(&self, file: &str, text: &str) {
        std::fs::write(self.dir.path().join(file), text).unwrap();
    }
    pub fn get(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(file)).unwrap_or_default()
    }
    pub fn exe(&self) -> PathBuf {
        self.dir.path().join("claude")
    }
    pub fn work(&self) -> PathBuf {
        self.dir.path().join("work")
    }
}

pub fn is_empty(p: &Path) -> bool {
    std::fs::read_dir(p).unwrap().next().is_none()
}
