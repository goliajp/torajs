//! Synchronous evaluation of a deferred module: EvaluateModuleSync and
//! ReadyForSyncExecution from the import-defer proposal (§16.2.1.4.1 of
//! the proposal's specification draft).

use core::fmt;

use super::{EvalError, Graph, Host, Machine, Status};

/// Why [`Machine::evaluate_sync`] did not finish evaluation.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncError<E> {
    /// ReadyForSyncExecution is false: the module or a dependency has
    /// top-level await or is being evaluated. The caller throws a
    /// TypeError; nothing ran.
    NotReady,
    /// Evaluation threw this value, now or in an earlier evaluation.
    Thrown(E),
    /// The input does not fit the graph or the module's state.
    Invalid(EvalError),
}

impl<E> fmt::Display for SyncError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReady => f.write_str("module is not ready for synchronous execution"),
            Self::Thrown(_) => f.write_str("module evaluation threw"),
            Self::Invalid(_) => f.write_str("input does not fit the module graph"),
        }
    }
}

impl<E: fmt::Debug> core::error::Error for SyncError<E> {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            Self::NotReady | Self::Thrown(_) => None,
        }
    }
}

impl<E> From<EvalError> for SyncError<E> {
    fn from(e: EvalError) -> Self {
        Self::Invalid(e)
    }
}

impl<E: Clone> Machine<'_, E> {
    /// EvaluateModuleSync (import-defer proposal): evaluates `unit` and
    /// its dependencies synchronously, as the first access to a deferred
    /// namespace does.
    ///
    /// When ReadyForSyncExecution holds, this is [`Machine::evaluate`],
    /// and the evaluation is guaranteed to finish within the call; the
    /// result is that of the promise it settled.
    ///
    /// # Errors
    ///
    /// [`SyncError::NotReady`] when the module or a dependency has
    /// top-level await or is being evaluated, [`SyncError::Thrown`] with
    /// the error recorded on the module's cycle root, and
    /// [`SyncError::Invalid`] for input that does not fit.
    pub fn evaluate_sync<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        unit: u32,
    ) -> Result<(), SyncError<E>> {
        self.check(graph).map_err(SyncError::Invalid)?;
        self.index(unit).map_err(SyncError::Invalid)?;
        if !self.ready_for_sync_execution(graph, unit) {
            return Err(SyncError::NotReady);
        }
        let root = self
            .evaluate(graph, host, unit)
            .map_err(SyncError::Invalid)?;
        let s = &self.states[root as usize];
        match (s.status, &s.error) {
            (Status::Evaluated, None) => Ok(()),
            (Status::Evaluated, Some(e)) => Err(SyncError::Thrown(e.clone())),
            _ => Err(SyncError::Invalid(EvalError::UnexpectedState)),
        }
    }

    /// ReadyForSyncExecution over every module reachable from `unit`
    /// through modules whose strongly connected component has not been
    /// evaluated, deferred edges included. The `seen` list is kept in
    /// `queue`, which also serves as the work list.
    fn ready_for_sync_execution(&mut self, graph: &Graph<'_>, unit: u32) -> bool {
        self.states[unit as usize].queued = true;
        self.queue[0] = unit;
        let mut len = 1usize;
        let mut next = 0usize;
        let mut ready = true;
        while next < len {
            let m = self.queue[next];
            next += 1;
            let s = &self.states[m as usize];
            // IsModuleSCCEvaluated
            if self.states[s.scc_root(m) as usize].status == Status::Evaluated {
                continue;
            }
            if matches!(s.status, Status::Evaluating | Status::EvaluatingAsync)
                || graph.unit(m).has_tla
            {
                ready = false;
                break;
            }
            for e in graph.edge_range(m) {
                let t = graph.edge(e).target;
                let ts = &mut self.states[t as usize];
                if !ts.queued {
                    ts.queued = true;
                    self.queue[len] = t;
                    len += 1;
                }
            }
        }
        for &m in &self.queue[..len] {
            self.states[m as usize].queued = false;
        }
        ready
    }
}
