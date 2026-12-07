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
