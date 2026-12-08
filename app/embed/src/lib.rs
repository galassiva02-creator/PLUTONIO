//! Ricerca per significato (Fase 7, `specs/phase-7-blueprint.md` §2, §8).
//!
//! L'unico modulo di Plutonio che carica il modello locale di vettori. Non usa la rete: i file del
//! modello e la libreria ONNX Runtime arrivano già scaricati e la loro impronta viene controllata
//! prima di caricarli. Il resto dell'app vede solo l'interfaccia [`EmbeddingProvider`].
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Che cosa dichiara ogni fornitore di vettori (master §24): da dove vengono i vettori e se i
/// contenuti lasciano il computer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProviderInfo {
    pub provider: String,
    pub model: String,
    pub model_revision: String,
    pub dim: usize,
    pub leaves_device: bool,
}

#[derive(Debug)]
pub enum EmbedError {
    /// Un file del modello manca o non ha l'impronta attesa.
    ModelFile { file: String, reason: String },
    /// La libreria ONNX Runtime non si carica.
    Runtime(String),
    /// Errore del modello durante il calcolo.
    Inference(String),
}

impl fmt::Display for EmbedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EmbedError::ModelFile { file, reason } => write!(f, "file del modello {file}: {reason}"),
            EmbedError::Runtime(m) => write!(f, "ONNX Runtime: {m}"),
            EmbedError::Inference(m) => write!(f, "calcolo dei vettori: {m}"),
        }
    }
}
impl std::error::Error for EmbedError {}

pub type Result<T> = std::result::Result<T, EmbedError>;

/// Interfaccia di ogni fornitore di vettori. I vettori restituiti sono normalizzati (lunghezza 1).
pub trait EmbeddingProvider {
    fn info(&self) -> &ProviderInfo;
    /// Vettori dei pezzi di documento.
    fn embed_passages(&mut self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;
    /// Vettore di una domanda di ricerca.
    fn embed_query(&mut self, text: &str) -> Result<Vec<f32>>;
}

/// Somiglianza fra due vettori normalizzati (prodotto scalare); 0 se le lunghezze non coincidono.
pub fn similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
    v
}

/// Vettori in byte per il database (f32 little-endian) e ritorno.
pub fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
pub fn from_blob(b: &[u8]) -> Option<Vec<f32>> {
    if b.len() % 4 != 0 {
        return None;
    }
    Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// Un file del modello: percorso nel repository di origine e, quando noto, impronta attesa.
#[derive(Debug, Clone, Serialize)]
pub struct ModelFile {
    pub path: &'static str,
    pub sha256: Option<&'static str>,
}

/// Descrizione fissa di un modello: origine, revisione, file.
#[derive(Debug, Clone, Serialize)]
pub struct ModelSpec {
    pub repo: &'static str,
    /// Revisione (commit) di Hugging Face.
    pub revision: &'static str,
    pub license: &'static str,
    pub dim: usize,
    pub max_length: usize,
    pub query_prefix: &'static str,
    pub passage_prefix: &'static str,
    pub files: &'static [ModelFile],
}

/// `intfloat/multilingual-e5-small` (licenza MIT), file ONNX della cartella `onnx/`.
/// Revisione e impronte fissate con lo scaricamento vero della P7-00 sul PC (2026-12-07): l'impronta
/// di `model.onnx` coincide con quella mostrata da Hugging Face.
pub const E5_SMALL: ModelSpec = ModelSpec {
    repo: "intfloat/multilingual-e5-small",
    revision: "614241f622f53c4eeff9890bdc4f31cfecc418b3",
    license: "MIT",
    dim: 384,
    max_length: 512,
    query_prefix: "query: ",
    passage_prefix: "passage: ",
    files: &[
        ModelFile { path: "onnx/model.onnx", sha256: Some("ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665") },
        ModelFile { path: "onnx/tokenizer.json", sha256: Some("0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39") },
        ModelFile { path: "onnx/config.json", sha256: Some("bbb7c1333fc4b3e27fbc9cd5d2070aabcc1d4dfb99917c3633e772f97545a6b6") },
        ModelFile { path: "onnx/special_tokens_map.json", sha256: Some("d05497f1da52c5e09554c0cd874037a083e1dc1b9cfd48034d1c717f1afc07a7") },
        ModelFile { path: "onnx/tokenizer_config.json", sha256: Some("a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b") },
    ],
};

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Legge un file del modello dalla cartella `dir` (stessa struttura del repository) e ne
/// controlla l'impronta quando è nota.
fn read_checked(dir: &Path, f: &ModelFile) -> Result<Vec<u8>> {
    let p = dir.join(f.path);
    let bytes = std::fs::read(&p).map_err(|e| EmbedError::ModelFile { file: f.path.into(), reason: e.to_string() })?;
    if let Some(want) = f.sha256 {
        let got = format!("{:x}", Sha256::digest(&bytes));
        if got != want {
            return Err(EmbedError::ModelFile { file: f.path.into(), reason: format!("impronta {got}, attesa {want}") });
        }
    }
    Ok(bytes)
}

// L'ambiente di ONNX Runtime resta vivo per tutta la durata del processo.
static RUNTIME: std::sync::OnceLock<ort::environment::Environment> = std::sync::OnceLock::new();

/// Carica una sola volta la libreria ONNX Runtime da un percorso esplicito (mai dal sistema).
pub fn init_runtime(library: &Path) -> Result<()> {
    if !library.is_file() {
        return Err(EmbedError::Runtime(format!("libreria non trovata: {}", library.display())));
    }
    if RUNTIME.get().is_some() {
        return Ok(());
    }
    let builder = ort::init_from(library).map_err(|e| EmbedError::Runtime(e.to_string()))?;
    let env = builder.with_name("plutonio-embed").with_telemetry(false).build().map_err(|e| EmbedError::Runtime(e.to_string()))?;
    let _ = RUNTIME.set(env);
    Ok(())
}

/// Modello E5 locale via `fastembed` con ONNX Runtime caricato dinamicamente.
pub struct OnnxE5 {
    info: ProviderInfo,
    spec: ModelSpec,
    model: fastembed::TextEmbedding,
}

impl OnnxE5 {
    /// `dir` contiene i file del modello; `init_runtime` va chiamata prima.
    pub fn load(dir: &Path, spec: ModelSpec, revision: &str) -> Result<Self> {
        let bytes: Vec<Vec<u8>> = spec.files.iter().map(|f| read_checked(dir, f)).collect::<Result<_>>()?;
        let tokenizer = fastembed::TokenizerFiles {
            tokenizer_file: bytes[1].clone(),
            config_file: bytes[2].clone(),
            special_tokens_map_file: bytes[3].clone(),
            tokenizer_config_file: bytes[4].clone(),
        };
        let user = fastembed::UserDefinedEmbeddingModel::new(bytes[0].clone(), tokenizer).with_pooling(fastembed::Pooling::Mean);
        // Si passa l'ambiente creato da `init_runtime`: fastembed altrimenti ne crea un secondo e
        // ONNX Runtime lo rifiuta (difetto visto alla prima P7-00 sul PC, 2026-12-07).
        let env = RUNTIME.get().cloned().ok_or_else(|| EmbedError::Runtime("ONNX Runtime non inizializzato: chiamare init_runtime".into()))?;
        let mut opts = fastembed::InitOptionsUserDefined::default().with_environment(env);
        opts.max_length = spec.max_length;
        let model = fastembed::TextEmbedding::try_new_from_user_defined(user, opts).map_err(|e| EmbedError::Runtime(e.to_string()))?;
        Ok(OnnxE5 {
            info: ProviderInfo {
                provider: "local-onnx".into(),
                model: spec.repo.into(),
                model_revision: revision.into(),
                dim: spec.dim,
                leaves_device: false,
            },
            spec,
            model,
        })
    }

    fn run(&mut self, prefix: &str, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let input: Vec<String> = texts.iter().map(|t| format!("{prefix}{t}")).collect();
        let out = self.model.embed(&input, Some(16)).map_err(|e| EmbedError::Inference(e.to_string()))?;
        Ok(out.into_iter().map(normalize).collect())
    }
}

impl EmbeddingProvider for OnnxE5 {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }
    fn embed_passages(&mut self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let p = self.spec.passage_prefix;
        self.run(p, texts)
    }
    fn embed_query(&mut self, text: &str) -> Result<Vec<f32>> {
        let p = self.spec.query_prefix;
        Ok(self.run(p, &[text])?.remove(0))
    }
}

/// Fornitore finto e deterministico per le prove in cloud (dove Hugging Face non è raggiungibile):
/// vettori da trigrammi di caratteri. **Non** è una ricerca per significato e non va mai usato
/// nell'app: serve solo a provare indice, isolamento e fusione.
pub struct HashingProvider {
    info: ProviderInfo,
}

impl HashingProvider {
    pub fn new(dim: usize) -> Self {
        HashingProvider {
            info: ProviderInfo { provider: "test-hashing".into(), model: "trigram-hash".into(), model_revision: "1".into(), dim, leaves_device: false },
        }
    }
    fn vec(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0f32; self.info.dim];
        let chars: Vec<char> = format!("  {}  ", text.to_lowercase()).chars().collect();
        for w in chars.windows(3) {
            let s: String = w.iter().collect();
            let h = Sha256::digest(s.as_bytes());
            let i = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) as usize % self.info.dim;
            v[i] += 1.0;
        }
        normalize(v)
    }
}

impl EmbeddingProvider for HashingProvider {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }
    fn embed_passages(&mut self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| self.vec(t)).collect())
    }
    fn embed_query(&mut self, text: &str) -> Result<Vec<f32>> {
        Ok(self.vec(text))
    }
}

/// Nome del file della libreria ONNX Runtime nel pacchetto ufficiale di Microsoft.
pub fn runtime_library_name() -> &'static str {
    if cfg!(windows) {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    }
}

/// Cerca la libreria nella cartella `lib` di un pacchetto ufficiale estratto.
pub fn find_runtime_library(root: &Path) -> Option<PathBuf> {
    let name = runtime_library_name();
    let direct = root.join("lib").join(name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(root).ok()?.flatten().map(|e| e.path().join("lib").join(name)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_roundtrip_and_similarity() {
        let v = normalize(vec![3.0, 4.0]);
        assert!((similarity(&v, &v) - 1.0).abs() < 1e-6);
        assert_eq!(from_blob(&to_blob(&v)).unwrap(), v);
        assert!(from_blob(&[1, 2, 3]).is_none());
        assert_eq!(similarity(&[1.0], &[1.0, 0.0]), 0.0);
    }

    #[test]
    fn hashing_provider_is_deterministic_and_normalized() {
        let mut p = HashingProvider::new(64);
        let a = p.embed_query("rimozione del plugin").unwrap();
        let b = p.embed_passages(&["rimozione del plugin"]).unwrap().remove(0);
        assert_eq!(a, b);
        assert!((similarity(&a, &a) - 1.0).abs() < 1e-5);
        assert!(!p.info().leaves_device);
    }

    #[test]
    fn missing_model_file_is_a_typed_error() {
        let d = tempfile::tempdir().unwrap();
        let e = OnnxE5::load(d.path(), E5_SMALL, "x").err().unwrap();
        assert!(matches!(e, EmbedError::ModelFile { .. }));
    }

    /// Con la libreria vera (variabile PLUTONIO_ORT_LIB) un modello finto arriva fino a ONNX Runtime
    /// senza l'errore «environment already exists» della prima P7-00.
    #[test]
    fn runtime_environment_is_reused() {
        let Ok(lib) = std::env::var("PLUTONIO_ORT_LIB") else { return };
        const NO_HASH: ModelSpec = ModelSpec {
            files: &[
                ModelFile { path: "m.onnx", sha256: None },
                ModelFile { path: "t.json", sha256: None },
                ModelFile { path: "c.json", sha256: None },
                ModelFile { path: "s.json", sha256: None },
                ModelFile { path: "tc.json", sha256: None },
            ],
            ..E5_SMALL
        };
        let d = tempfile::tempdir().unwrap();
        for f in NO_HASH.files {
            std::fs::write(d.path().join(f.path), b"{}").unwrap();
        }
        assert!(matches!(OnnxE5::load(d.path(), NO_HASH, "x").err().unwrap(), EmbedError::Runtime(_)), "senza init_runtime");
        init_runtime(Path::new(&lib)).unwrap();
        init_runtime(Path::new(&lib)).unwrap();
        let e = OnnxE5::load(d.path(), NO_HASH, "x").err().unwrap().to_string();
        assert!(!e.contains("already exists"), "{e}");
    }

    #[test]
    fn wrong_hash_is_refused() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("onnx")).unwrap();
        std::fs::write(d.path().join("onnx/model.onnx"), b"not a model").unwrap();
        let e = OnnxE5::load(d.path(), E5_SMALL, "x").err().unwrap();
        assert!(e.to_string().contains("impronta"), "{e}");
    }
}
