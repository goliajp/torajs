//! Link and InnerModuleLinking (ECMA-262 §16.2.1.6.1.2) without
//! recursion, in the same shape as the evaluation traversal: modules
//! still linking are on the `stack` work area, modules being traversed
//! on the `queue` work area.

use core::fmt;

use super::{EvalError, Graph, Machine, Status};

/// The effect of linking, supplied by the caller.
pub trait Linker {
    /// A handle to a thrown value, typically a SyntaxError for an import
    /// that does not resolve.
    type Error;

    /// InitializeEnvironment: resolves the module's imported bindings
    /// and creates its environment.
    ///
    /// # Errors
    ///
    /// The value thrown when a binding does not resolve.
    fn initialize_environment(&mut self, unit: u32) -> Result<(), Self::Error>;
}

/// Why [`Machine::link`] failed.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkError<E> {
    /// InitializeEnvironment threw; every module that was still linking
    /// is unlinked again and the link can be retried.
    Thrown(E),
    /// The input does not fit the graph or the module's state.
    Invalid(EvalError),
}

impl<E> fmt::Display for LinkError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Thrown(_) => f.write_str("module linking threw"),
            Self::Invalid(_) => f.write_str("input does not fit the module graph"),
        }
    }
}

impl<E: fmt::Debug> core::error::Error for LinkError<E> {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            Self::Thrown(_) => None,
        }
    }
}

impl<E> From<EvalError> for LinkError<E> {
    fn from(e: EvalError) -> Self {
        Self::Invalid(e)
    }
}

impl<E: Clone> Machine<'_, E> {
    /// Link() (§16.2.1.6.1.2) on `unit`: every unlinked module reachable
    /// from it, deferred edges included, is linked, a strongly connected
    /// component at a time, calling
    /// [`Linker::initialize_environment`] for each in depth-first
    /// post-order.
    ///
    /// # Errors
    ///
    /// [`LinkError::Thrown`] with the value InitializeEnvironment threw,
    /// after the modules still linking went back to
    /// [`Status::Unlinked`]; modules whose component finished stay
    /// linked. [`LinkError::Invalid`] for input that does not fit, or
    /// when a reached module is in the middle of an evaluation.
    pub fn link<L: Linker>(
        &mut self,
        graph: &Graph<'_>,
        linker: &mut L,
        unit: u32,
    ) -> Result<(), LinkError<L::Error>> {
        self.check(graph)?;
        let unit = self.index(unit)?;
        let mut scc = 0usize;
        let result = self.inner_linking(graph, linker, unit, &mut scc);
        if result.is_err() {
            for &r in &self.stack[..scc] {
                self.states[r as usize].status = Status::Unlinked;
            }
        }
        result
    }

    fn inner_linking<L: Linker>(
        &mut self,
        graph: &Graph<'_>,
        linker: &mut L,
        root: u32,
        scc: &mut usize,
    ) -> Result<(), LinkError<L::Error>> {
        let mut index = 0u32;
        if !self.enter_linking(root, &mut index, scc)? {
            return Ok(());
        }
        self.queue[0] = root;
        let mut depth = 1usize;
        while depth > 0 {
            let m = self.queue[depth - 1];
            let range = graph.edge_range(m);
            let next = range.start + self.states[m as usize].cursor;
            if next < range.end {
                self.states[m as usize].cursor += 1;
                let req = graph.edge(next).target;
                if self.enter_linking(req, &mut index, scc)? {
                    self.queue[depth] = req;
                    depth += 1;
                } else {
                    self.after_link_request(m, req);
                }
                continue;
            }
            linker
                .initialize_environment(m)
                .map_err(LinkError::Thrown)?;
            let s = &self.states[m as usize];
            debug_assert!(s.dfs_ancestor_index <= s.dfs_index);
            if s.dfs_ancestor_index == s.dfs_index {
                loop {
                    *scc -= 1;
                    let r = self.stack[*scc];
                    self.states[r as usize].status = Status::Linked;
                    if r == m {
                        break;
                    }
                }
            }
            depth -= 1;
            if depth > 0 {
                self.after_link_request(self.queue[depth - 1], m);
            }
        }
        Ok(())
    }

    /// Steps 2–8 of InnerModuleLinking; `true` when the module is now
    /// being traversed.
    fn enter_linking(
        &mut self,
        m: u32,
        index: &mut u32,
        scc: &mut usize,
    ) -> Result<bool, EvalError> {
        let s = &mut self.states[m as usize];
        match s.status {
            Status::Linking | Status::Linked | Status::EvaluatingAsync | Status::Evaluated => {
                Ok(false)
            }
            Status::Evaluating => Err(EvalError::UnexpectedState),
            Status::Unlinked => {
                s.status = Status::Linking;
                s.dfs_index = *index;
                s.dfs_ancestor_index = *index;
                s.cursor = 0;
                *index += 1;
                self.stack[*scc] = m;
                *scc += 1;
                Ok(true)
            }
        }
    }

    /// Step 9.c, after InnerModuleLinking(`req`) returned for a request
    /// of module `m`.
    fn after_link_request(&mut self, m: u32, req: u32) {
        let rs = &self.states[req as usize];
        if rs.status == Status::Linking {
            let a = rs.dfs_ancestor_index;
            let ms = &mut self.states[m as usize];
            ms.dfs_ancestor_index = ms.dfs_ancestor_index.min(a);
        }
    }
}
