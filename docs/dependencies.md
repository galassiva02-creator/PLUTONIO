# Dipendenze dell'app — PLUTONIO

**Rilevate il 2026-12-07** con `python3 execution/scripts/list_dependencies.py` (usa `cargo metadata` su `app/`). Licenze come dichiarate dai pacchetti su crates.io; non verificate file per file. Versioni fissate in `app/Cargo.lock`.

## Dirette

| Pacchetto | Versione | Licenza dichiarata | A che cosa serve |
|---|---|---|---|
| jsonschema | 0.64.1 | MIT | validazione dei record con gli schemi JSON (senza funzioni di rete) |
| regex | 1.13.2 | MIT OR Apache-2.0 | modelli per il mascheramento dei segreti |
| rusqlite | 0.43.0 | MIT | SQLite incluso (bundled), accesso al database |
| serde | 1.0.229 | MIT OR Apache-2.0 | serializzazione dei dati |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | JSON |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | hash SHA-256 |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | cartelle temporanee nelle prove (solo sviluppo) |
| ulid | 3.0.0 | MIT | identificatori ULID |

## Tutte (dirette e indirette)

114 pacchetti, compresi quelli usati solo su altri sistemi operativi o solo nelle prove.

| Licenza dichiarata | Pacchetti |
|---|---|
| MIT OR Apache-2.0 | 66 |
| MIT | 21 |
| Apache-2.0 OR MIT | 7 |
| MIT/Apache-2.0 | 5 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 4 |
| Unlicense OR MIT | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| MIT-0 | 1 |
| Apache-2.0/MIT | 1 |
| Zlib | 1 |
| Apache-2.0 | 1 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 |

Tutte permissive. Dove compare LGPL è solo un'alternativa a MIT/Apache, a scelta di chi usa il pacchetto. SQLite, incluso tramite `libsqlite3-sys`, è di pubblico dominio secondo il suo autore (inferenza dalla documentazione di SQLite, non riverificata).

## Elenco completo

```
ahash 0.8.16 | MIT OR Apache-2.0
aho-corasick 1.1.5 | Unlicense OR MIT
allocator-api2 0.2.22 | MIT OR Apache-2.0
autocfg 1.5.1 | Apache-2.0 OR MIT
bit-set 0.8.0 | Apache-2.0 OR MIT
bit-vec 0.8.0 | Apache-2.0 OR MIT
bitflags 2.13.2 | MIT OR Apache-2.0
block-buffer 0.12.1 | MIT OR Apache-2.0
borrow-or-share 0.2.4 | MIT-0
bumpalo 3.20.4 | MIT OR Apache-2.0
bytecount 0.6.9 | Apache-2.0/MIT
cc 1.13.0 | MIT OR Apache-2.0
cfg-if 1.0.5 | MIT OR Apache-2.0
chacha20 0.10.2 | MIT OR Apache-2.0
const-oid 0.10.3 | Apache-2.0 OR MIT
cpufeatures 0.3.1 | MIT OR Apache-2.0
crypto-common 0.2.2 | MIT OR Apache-2.0
data-encoding 2.11.1 | MIT
digest 0.11.3 | MIT OR Apache-2.0
email_address 0.2.10 | MIT OR Apache-2.0
equivalent 1.0.3 | Apache-2.0 OR MIT
errno 0.3.15 | MIT OR Apache-2.0
fallible-iterator 0.3.0 | MIT/Apache-2.0
fallible-streaming-iterator 0.1.9 | MIT/Apache-2.0
fancy-regex 0.20.2 | MIT
fastrand 2.5.0 | Apache-2.0 OR MIT
find-msvc-tools 0.1.17 | MIT OR Apache-2.0
fluent-uri 0.4.1 | MIT
foldhash 0.2.0 | Zlib
futures-core 0.3.34 | MIT OR Apache-2.0
futures-task 0.3.34 | MIT OR Apache-2.0
futures-util 0.3.34 | MIT OR Apache-2.0
getrandom 0.3.4 | MIT OR Apache-2.0
getrandom 0.4.4 | MIT OR Apache-2.0
hashbrown 0.17.2 | MIT OR Apache-2.0
hashlink 0.12.2 | MIT OR Apache-2.0
heck 0.5.0 | MIT OR Apache-2.0
hybrid-array 0.4.15 | MIT OR Apache-2.0
itoa 1.0.19 | MIT OR Apache-2.0
js-sys 0.3.107 | MIT OR Apache-2.0
jsonschema 0.64.1 | MIT
jsonschema-regex 0.64.1 | MIT
jsonschema-value 0.64.1 | MIT
libc 0.2.191 | MIT OR Apache-2.0
libsqlite3-sys 0.40.0 | MIT
linux-raw-sys 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT
lock_api 0.4.14 | MIT OR Apache-2.0
memchr 2.8.4 | Unlicense OR MIT
micromap 0.3.0 | MIT
num-bigint 0.4.8 | MIT OR Apache-2.0
num-cmp 0.1.0 | MIT/Apache-2.0
num-integer 0.1.47 | MIT OR Apache-2.0
num-traits 0.2.19 | MIT OR Apache-2.0
once_cell 1.21.4 | MIT OR Apache-2.0
outref 0.5.2 | MIT
parking_lot 0.12.5 | MIT OR Apache-2.0
parking_lot_core 0.9.12 | MIT OR Apache-2.0
percent-encoding 2.3.2 | MIT OR Apache-2.0
pin-project-lite 0.2.19 | Apache-2.0 OR MIT
pkg-config 0.3.34 | MIT OR Apache-2.0
proc-macro2 1.0.107 | MIT OR Apache-2.0
quote 1.0.47 | MIT OR Apache-2.0
r-efi 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later
r-efi 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later
rand 0.10.4 | MIT OR Apache-2.0
rand_core 0.10.1 | MIT OR Apache-2.0
redox_syscall 0.5.18 | MIT
ref-cast 1.0.27 | MIT OR Apache-2.0
ref-cast-impl 1.0.27 | MIT OR Apache-2.0
referencing 0.64.1 | MIT
regex 1.13.2 | MIT OR Apache-2.0
regex-automata 0.4.19 | MIT OR Apache-2.0
regex-syntax 0.8.12 | MIT OR Apache-2.0
rsqlite-vfs 0.2.0 | MIT
rusqlite 0.43.0 | MIT
rustix 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT
rustversion 1.0.23 | MIT OR Apache-2.0
scopeguard 1.2.0 | MIT OR Apache-2.0
serde 1.0.229 | MIT OR Apache-2.0
serde_core 1.0.229 | MIT OR Apache-2.0
serde_derive 1.0.229 | MIT OR Apache-2.0
serde_json 1.0.157 | MIT OR Apache-2.0
sha2 0.11.3 | MIT OR Apache-2.0
shlex 2.0.1 | MIT OR Apache-2.0
slab 0.4.12 | MIT
smallvec 1.16.6 | MIT OR Apache-2.0
sqlite-wasm-rs 0.6.3 | MIT
strum 0.28.0 | MIT
strum_macros 0.28.0 | MIT
syn 2.0.119 | MIT OR Apache-2.0
syn 3.0.10 | MIT OR Apache-2.0
tempfile 3.27.0 | MIT OR Apache-2.0
thiserror 2.0.21 | MIT OR Apache-2.0
thiserror-impl 2.0.21 | MIT OR Apache-2.0
typenum 1.20.1 | MIT OR Apache-2.0
ulid 3.0.0 | MIT
unicode-general-category 1.1.0 | Apache-2.0
unicode-ident 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0
uuid-simd 0.8.0 | MIT
vcpkg 0.2.15 | MIT/Apache-2.0
version_check 0.9.5 | MIT/Apache-2.0
vsimd 0.8.0 | MIT
wasip2 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT
wasm-bindgen 0.2.130 | MIT OR Apache-2.0
wasm-bindgen-macro 0.2.130 | MIT OR Apache-2.0
wasm-bindgen-macro-support 0.2.130 | MIT OR Apache-2.0
wasm-bindgen-shared 0.2.130 | MIT OR Apache-2.0
web-time 1.1.0 | MIT OR Apache-2.0
windows-link 0.2.1 | MIT OR Apache-2.0
windows-sys 0.61.2 | MIT OR Apache-2.0
wit-bindgen 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT
zerocopy 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT
zerocopy-derive 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT
zmij 1.0.23 | MIT
```
