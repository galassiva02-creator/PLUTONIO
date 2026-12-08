//! Motore finto per le prove: restituisce risposte registrate, in ordine, e annota le richieste.
use crate::{ModelError, ModelProvider, ModelReply, ModelRequest, Outcome, RuntimeInfo};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Default)]
pub struct ScriptedProvider {
    replies: RefCell<VecDeque<Result<Value, ModelError>>>,
    seen: RefCell<Vec<ModelRequest>>,
}

impl ScriptedProvider {
    pub fn new(replies: impl IntoIterator<Item = Result<Value, ModelError>>) -> Self {
        ScriptedProvider { replies: RefCell::new(replies.into_iter().collect()), seen: RefCell::default() }
    }

    pub fn push(&self, reply: Result<Value, ModelError>) {
        self.replies.borrow_mut().push_back(reply);
    }

    /// Richieste ricevute, per controllare che cosa sarebbe stato mandato a Claude.
    pub fn requests(&self) -> Vec<ModelRequest> {
        self.seen.borrow().clone()
    }
}

impl ModelProvider for ScriptedProvider {
    fn name(&self) -> &'static str {
        "scripted"
    }

    fn preflight(&self) -> Result<RuntimeInfo, ModelError> {
        Ok(RuntimeInfo { provider: "scripted", version: None, auth_method: None })
    }

    fn call(&self, req: &ModelRequest) -> Result<ModelReply, ModelError> {
        self.seen.borrow_mut().push(req.clone());
        match self.replies.borrow_mut().pop_front() {
            Some(Ok(v)) => Ok(ModelReply { structured: v, cost_usd_estimate: Some(0.0), duration_ms: 0 }),
            Some(Err(e)) => Err(e),
            None => Err(ModelError::new(Outcome::ProcessError, "Risposta registrata mancante.", "scripted: coda vuota")),
        }
    }
}

/// Un passo finto: righe di `stream-json` da rileggere (con `{{CWD}}` al posto della cartella di lavoro, già
/// pronta per stare dentro una stringa JSON) e file da scrivere nella copia di lavoro come se li avesse
/// scritti Claude (`None` = cancella).
#[derive(Debug, Clone, Default)]
pub struct ScriptedStep {
    pub lines: Vec<String>,
    pub writes: Vec<(String, Option<Vec<u8>>)>,
    /// Pausa prima di ogni riga, per provare tempo massimo e «Ferma».
    pub delay: std::time::Duration,
}

/// Claude Code finto per i passi dei compiti (prove della Fase 6): non avvia processi.
#[derive(Default)]
pub struct ScriptedStepRunner {
    steps: std::sync::Mutex<VecDeque<ScriptedStep>>,
    seen: std::sync::Mutex<Vec<crate::StepSpec>>,
    pub cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ScriptedStepRunner {
    pub fn new(steps: impl IntoIterator<Item = ScriptedStep>) -> Self {
        ScriptedStepRunner { steps: std::sync::Mutex::new(steps.into_iter().collect()), ..Default::default() }
    }

    pub fn specs(&self) -> Vec<crate::StepSpec> {
        self.seen.lock().unwrap().clone()
    }
}

impl crate::StepRunner for ScriptedStepRunner {
    fn run_step(&self, spec: &crate::StepSpec, on_line: &mut dyn FnMut(&str) -> crate::Control) -> Result<crate::StepRun, ModelError> {
        crate::claude::step_args(spec)?;
        self.seen.lock().unwrap().push(spec.clone());
        let step = self.steps.lock().unwrap().pop_front().unwrap_or_default();
        let start = std::time::Instant::now();
        let cwd = serde_json::to_string(&spec.cwd.display().to_string()).unwrap_or_default();
        let cwd = cwd.trim_matches('"').to_string();
        for (path, bytes) in &step.writes {
            let p = spec.cwd.join(path);
            match bytes {
                Some(b) => {
                    if let Some(d) = p.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(&p, b);
                }
                None => {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        let mut bytes = 0u64;
        let mut offline = 0u32;
        for l in &step.lines {
            std::thread::sleep(step.delay);
            if self.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(crate::StepRun { end: crate::StepEnd::Cancelled, code: None, duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes });
            }
            if start.elapsed() >= spec.timeout {
                return Ok(crate::StepRun { end: crate::StepEnd::TimedOut, code: None, duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes });
            }
            let line = l.replace("{{CWD}}", &cwd);
            bytes += line.len() as u64 + 1;
            if bytes > spec.max_output_bytes {
                return Ok(crate::StepRun { end: crate::StepEnd::OutputTooLarge, code: None, duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes });
            }
            // Come il lanciatore vero: tentativi senza risposta HTTP ripetuti = niente rete (tappa 8.0).
            if crate::is_offline_retry(&line) {
                offline += 1;
                if offline >= crate::OFFLINE_RETRIES {
                    return Ok(crate::StepRun { end: crate::StepEnd::Offline, code: None, duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes });
                }
            }
            if on_line(&line) == crate::Control::Stop {
                return Ok(crate::StepRun { end: crate::StepEnd::Stopped, code: None, duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes });
            }
        }
        Ok(crate::StepRun { end: crate::StepEnd::Exited, code: Some(0), duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes })
    }
}
