//! Completion of asynchronous module execution: AsyncModuleExecutionFulfilled,
//! GatherAvailableAncestors and AsyncModuleExecutionRejected (ECMA-262
//! §16.2.1.6.1.3.3–16.2.1.6.1.3.5), without recursion.

use super::{AsyncOrder, EvalError, Graph, Host, Machine, Status};

impl<E: Clone> Machine<'_, E> {
    /// AsyncModuleExecutionFulfilled (§16.2.1.6.1.3.4): the promise of a
    /// module started with [`Host::execute_async`] fulfilled.
    ///
    /// Importers that no longer wait for anything run in the order of
    /// their [[AsyncEvaluationOrder]]: those with top-level await through
    /// [`Host::execute_async`], the others through [`Host::execute`], whose
    /// error rejects them as [`Machine::async_rejected`] does. Promises of
    /// capabilities held by modules that finish are settled.
    ///
    /// Nothing happens when the module has already failed, for example
    /// because a module in its strongly connected component threw.
    ///
    /// # Errors
    ///
    /// [`EvalError`] for indices or slice lengths that do not fit
    /// `graph`, and [`EvalError::UnexpectedState`] when `unit` is not a
    /// module with top-level await that is executing.
    pub fn async_fulfilled<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        unit: u32,
    ) -> Result<(), EvalError> {
        if !self.started_async(graph, unit)? {
            return Ok(());
        }
        let s = &mut self.states[unit as usize];
        s.async_order = AsyncOrder::Done;
        s.status = Status::Evaluated;
        if s.has_top_capability {
            host.settle(unit, Ok(()));
        }
        let len = self.gather_available_ancestors(graph, unit);
        let states = &*self.states;
        self.queue[..len].sort_unstable_by_key(|&m| match states[m as usize].async_order {
            AsyncOrder::Order(n) => n,
            AsyncOrder::Unset | AsyncOrder::Done => u32::MAX,
        });
        for i in 0..len {
            let m = self.queue[i];
            if self.states[m as usize].status == Status::Evaluated {
                debug_assert!(self.states[m as usize].error.is_some());
            } else if graph.unit(m).has_tla {
                host.execute_async(m);
            } else {
                match host.execute(m) {
                    Err(e) => self.reject(graph, host, m, e),
                    Ok(()) => {
                        let s = &mut self.states[m as usize];
                        s.async_order = AsyncOrder::Done;
                        s.status = Status::Evaluated;
                        if s.has_top_capability {
                            host.settle(m, Ok(()));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// AsyncModuleExecutionRejected (§16.2.1.6.1.3.5): the promise of a
    /// module started with [`Host::execute_async`] rejected with `error`.
    ///
    /// The module and every module waiting on it through
    /// [[AsyncParentModules]] record `error`; the promise of each
    /// capability among them is rejected before the error moves on to
    /// that module's own importers.
    ///
    /// # Errors
    ///
    /// As for [`Machine::async_fulfilled`].
    pub fn async_rejected<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        unit: u32,
        error: E,
    ) -> Result<(), EvalError> {
        if self.started_async(graph, unit)? {
            self.reject(graph, host, unit, error);
        }
        Ok(())
    }

    /// Checks a completion report; `false` when the module already failed.
    fn started_async(&self, graph: &Graph<'_>, unit: u32) -> Result<bool, EvalError> {
        self.check(graph)?;
        let s = &self.states[self.index(unit)? as usize];
        if s.status == Status::Evaluated && s.error.is_some() {
            return Ok(false);
        }
        let running = s.status == Status::EvaluatingAsync
            && matches!(s.async_order, AsyncOrder::Order(_))
            && graph.unit(unit).has_tla
            && s.pending_async_deps == 0;
        if running {
            Ok(true)
        } else {
            Err(EvalError::UnexpectedState)
        }
    }

    /// GatherAvailableAncestors (§16.2.1.6.1.3.3) into `queue`, returning
    /// the list's length.
    ///
    /// The list is a work list: entries without top-level await are
    /// expanded in turn instead of recursively. Which modules end up in
    /// it does not depend on the order of expansion, and the caller sorts
    /// it.
    fn gather_available_ancestors(&mut self, graph: &Graph<'_>, unit: u32) -> usize {
        let mut len = 0usize;
        let mut next = 0usize;
        let mut cur = unit;
        loop {
            for src in 0..graph.len() as u32 {
                for e in graph.edge_range(src) {
                    let mark = self.marks[e as usize];
                    if mark == 0 || self.registered_target(graph, e, mark) != cur {
                        continue;
                    }
                    let a = &self.states[src as usize];
                    let root = a.scc_root(src);
                    if a.queued || self.states[root as usize].error.is_some() {
                        continue;
                    }
                    let a = &mut self.states[src as usize];
                    debug_assert_eq!(a.status, Status::EvaluatingAsync);
                    debug_assert!(a.pending_async_deps > 0);
                    a.pending_async_deps -= 1;
                    if a.pending_async_deps == 0 {
                        a.queued = true;
                        self.queue[len] = src;
                        len += 1;
                    }
                }
            }
            loop {
                if next == len {
                    for &m in &self.queue[..len] {
                        self.states[m as usize].queued = false;
                    }
                    return len;
                }
                let m = self.queue[next];
                next += 1;
                if !graph.unit(m).has_tla {
                    cur = m;
                    break;
                }
            }
        }
    }

    /// AsyncModuleExecutionRejected on a module known to be waiting or
    /// executing; parents are visited depth first in the order they were
    /// registered, with `stack` holding the modules whose parents are
    /// still being walked.
    pub(super) fn reject<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        unit: u32,
        error: E,
    ) {
        self.record_rejection(host, unit, &error);
        self.stack[0] = unit;
        let mut depth = 1usize;
        while depth > 0 {
            let top = self.stack[depth - 1];
            let after = self.states[top as usize].cursor;
            let mut best: Option<(u32, u32)> = None;
            for src in 0..graph.len() as u32 {
                for e in graph.edge_range(src) {
                    let mark = self.marks[e as usize];
                    let seq = mark >> 1;
                    if mark == 0
                        || seq <= after
                        || best.is_some_and(|(s, _)| s < seq)
                        || self.registered_target(graph, e, mark) != top
                    {
                        continue;
                    }
                    best = Some((seq, src));
                }
            }
            let Some((seq, parent)) = best else {
                depth -= 1;
                continue;
            };
            self.states[top as usize].cursor = seq;
            if self.states[parent as usize].status == Status::Evaluated {
                debug_assert!(self.states[parent as usize].error.is_some());
                continue;
            }
            self.record_rejection(host, parent, &error);
            self.stack[depth] = parent;
            depth += 1;
        }
    }

    // steps 4–8 of AsyncModuleExecutionRejected
    fn record_rejection<H: Host<Error = E>>(&mut self, host: &mut H, m: u32, error: &E) {
        let s = &mut self.states[m as usize];
        debug_assert_eq!(s.status, Status::EvaluatingAsync);
        s.error = Some(error.clone());
        s.status = Status::Evaluated;
        s.async_order = AsyncOrder::Done;
        s.cursor = 0;
        if s.has_top_capability {
            host.settle(m, Err(error.clone()));
        }
    }

    // the module an edge's registration made an async parent of
    fn registered_target(&self, graph: &Graph<'_>, edge: u32, mark: u32) -> u32 {
        let t = graph.edge(edge).target;
        if mark & 1 == 1 {
            self.states[t as usize].scc_root(t)
        } else {
            t
        }
    }
}
