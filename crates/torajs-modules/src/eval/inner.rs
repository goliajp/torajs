//! InnerModuleEvaluation (ECMA-262 §16.2.1.6.1.3.1) without recursion.
//!
//! The specification's `stack` of modules still evaluating lives in the
//! machine's `stack` work area; the recursion itself is replaced by a
//! stack of modules being traversed in the `queue` work area, with each
//! module's position in its evaluation list kept in its state. A module
//! is on either stack at most once, so one word per module is enough for
//! each.

use super::{AsyncOrder, EvalError, Graph, Host, Machine, Status};

/// How a traversal ended.
pub(super) enum Outcome<E> {
    Normal,
    /// The abrupt completion of InnerModuleEvaluation.
    Thrown(E),
    /// A module reached by the traversal is not linked.
    Invalid(EvalError),
}

/// What visiting a module did.
enum Visit<E> {
    /// The module was linked and is now being traversed.
    Entered,
    /// Steps 2–3: nothing to do.
    Done,
    /// Step 2: the module recorded an error earlier.
    Thrown(E),
    /// Step 4 does not hold.
    Invalid(EvalError),
}

impl<E: Clone> Machine<'_, E> {
    /// Runs InnerModuleEvaluation(`root`, stack, 0). On return `scc` is
    /// the number of modules still on the specification's stack, which
    /// Evaluate marks as failed after a throw.
    pub(super) fn inner_evaluation<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        root: u32,
        scc: &mut usize,
    ) -> Outcome<E> {
        let mut index = 0u32;
        *scc = 0;
        match self.visit(graph, root, &mut index, scc, 1) {
            Visit::Entered => {}
            Visit::Done => return Outcome::Normal,
            Visit::Thrown(e) => return Outcome::Thrown(e),
            Visit::Invalid(err) => return Outcome::Invalid(err),
        }
        self.queue[0] = root;
        let mut depth = 1usize;
        while depth > 0 {
            let m = self.queue[depth - 1];
            if let Some((slot, req)) = self.next_item(graph, m) {
                match self.visit(graph, req, &mut index, scc, depth + 1) {
                    Visit::Entered => {
                        self.queue[depth] = req;
                        depth += 1;
                    }
                    Visit::Done => {
                        if let Err(e) = self.after_request(m, slot, req) {
                            return Outcome::Thrown(e);
                        }
                    }
                    Visit::Thrown(e) => return Outcome::Thrown(e),
                    Visit::Invalid(err) => return Outcome::Invalid(err),
                }
            } else {
                if let Err(e) = self.finish(graph, host, m, scc) {
                    return Outcome::Thrown(e);
                }
                depth -= 1;
                if depth > 0 {
                    let parent = self.queue[depth - 1];
                    let slot = self.current_slot(graph, parent);
                    if let Err(e) = self.after_request(parent, slot, m) {
                        return Outcome::Thrown(e);
                    }
                }
            }
        }
        Outcome::Normal
    }

    /// Steps 2–12: the entry into InnerModuleEvaluation(`m`), up to
    /// building its evaluation list; `queue[dfs_from..]` is free.
    fn visit(
        &mut self,
        graph: &Graph<'_>,
        m: u32,
        index: &mut u32,
        scc: &mut usize,
        dfs_from: usize,
    ) -> Visit<E> {
        let s = &mut self.states[m as usize];
        match s.status {
            Status::EvaluatingAsync | Status::Evaluated => match &s.error {
                None => Visit::Done,
                Some(e) => Visit::Thrown(e.clone()),
            },
            Status::Evaluating => Visit::Done,
            Status::Unlinked | Status::Linking => Visit::Invalid(EvalError::NotLinked),
            Status::Linked => {
                s.status = Status::Evaluating;
                s.dfs_index = *index;
                s.dfs_ancestor_index = *index;
                s.pending_async_deps = 0;
                s.cursor = 0;
                s.item = 0;
                *index += 1;
                self.stack[*scc] = m;
                *scc += 1;
                self.gather_lists(graph, m, *scc, dfs_from);
                Visit::Entered
            }
        }
    }

    /// After InnerModuleEvaluation(`req`) returned normally for the entry
    /// of `m`'s evaluation list whose registration word is `slot`.
    fn after_request(&mut self, m: u32, slot: usize, req: u32) -> Result<(), E> {
        let rs = &self.states[req as usize];
        let (target, via_root) = if rs.status == Status::Evaluating {
            let a = rs.dfs_ancestor_index;
            let ms = &mut self.states[m as usize];
            ms.dfs_ancestor_index = ms.dfs_ancestor_index.min(a);
            (req, false)
        } else {
            let root = rs.scc_root(req);
            if let Some(e) = &self.states[root as usize].error {
                return Err(e.clone());
            }
            (root, true)
        };
        if let AsyncOrder::Order(_) = self.states[target as usize].async_order {
            self.states[m as usize].pending_async_deps += 1;
            // append m to target.[[AsyncParentModules]]
            let seq = self.registrations.unwrap_or(0) + 1;
            self.registrations = Some(seq);
            self.marks[slot] = (seq << 1) | u32::from(via_root);
        }
        Ok(())
    }

    /// Steps 12–16, once every request of `m` has been traversed.
    fn finish<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        m: u32,
        scc: &mut usize,
    ) -> Result<(), E> {
        let s = &mut self.states[m as usize];
        if graph.unit(m).has_tla || s.pending_async_deps > 0 {
            debug_assert_eq!(s.async_order, AsyncOrder::Unset);
            s.async_order = AsyncOrder::Order(self.async_counter);
            self.async_counter += 1;
            if s.pending_async_deps == 0 {
                host.execute_async(m);
            }
        } else {
            host.execute(m)?;
        }
        let s = &self.states[m as usize];
        debug_assert!(s.dfs_ancestor_index <= s.dfs_index);
        if s.dfs_ancestor_index == s.dfs_index {
            loop {
                *scc -= 1;
                let r = self.stack[*scc];
                let rs = &mut self.states[r as usize];
                rs.status = if rs.async_order == AsyncOrder::Unset {
                    Status::Evaluated
                } else {
                    Status::EvaluatingAsync
                };
                rs.cycle_root = Some(m);
                if r == m {
                    break;
                }
            }
        }
        Ok(())
    }
}
