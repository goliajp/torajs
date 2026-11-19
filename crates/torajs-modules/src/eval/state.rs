//! The per-module fields of a Cyclic Module Record.

/// A module's [[Status]].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// Loaded and not linked, or a link attempt failed.
    Unlinked,
    /// Being traversed by a link.
    Linking,
    /// Linked and not evaluated yet.
    Linked,
    /// Being traversed by an evaluation.
    Evaluating,
    /// Waiting for asynchronous dependencies, or executing with
    /// top-level await.
    EvaluatingAsync,
    /// Evaluation finished, successfully or with
    /// [`UnitState::error`] set.
    Evaluated,
}

/// A module's [[AsyncEvaluationOrder]].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AsyncOrder {
    /// The module is fully synchronous, or has not been evaluated.
    Unset,
    /// The module or one of its dependencies is asynchronous; ancestors
    /// that become ready together execute in increasing order of this
    /// number.
    Order(u32),
    /// The asynchronous evaluation finished.
    Done,
}

/// The evaluation state of one module.
///
/// `E` is the caller's handle to a thrown value; the same handle is
/// cloned into every module that records the error.
#[derive(Debug, Clone)]
pub struct UnitState<E> {
    pub(crate) status: Status,
    pub(crate) error: Option<E>,
    pub(crate) dfs_index: u32,
    pub(crate) dfs_ancestor_index: u32,
    pub(crate) cycle_root: Option<u32>,
    pub(crate) async_order: AsyncOrder,
    pub(crate) pending_async_deps: u32,
    pub(crate) has_top_capability: bool,
    // next request to visit while evaluating; afterwards, the last async
    // parent registration consumed while propagating a rejection
    pub(crate) cursor: u32,
    // position within the module list of the deferred edge at `cursor`
    pub(crate) item: u32,
    // rank among all deferred edges of this module's first deferred edge,
    // set when the module is entered
    pub(crate) defer_rank: u32,
    // membership in a list one call is building; false between calls
    pub(crate) queued: bool,
}

impl<E> UnitState<E> {
    /// The state of a module that has been linked and not evaluated.
    pub const fn linked() -> Self {
        Self::with_status(Status::Linked)
    }

    /// The state of a module that has been loaded and not linked.
    pub const fn unlinked() -> Self {
        Self::with_status(Status::Unlinked)
    }

    pub(crate) const fn with_status(status: Status) -> Self {
        Self {
            status,
            error: None,
            dfs_index: 0,
            dfs_ancestor_index: 0,
            cycle_root: None,
            async_order: AsyncOrder::Unset,
            pending_async_deps: 0,
            has_top_capability: false,
            cursor: 0,
            item: 0,
            defer_rank: 0,
            queued: false,
        }
    }

    /// [[Status]].
    pub fn status(&self) -> Status {
        self.status
    }

    /// [[EvaluationError]]: the thrown value recorded when evaluation of
    /// this module, or of its strongly connected component, failed.
    pub fn error(&self) -> Option<&E> {
        self.error.as_ref()
    }

    /// [[DFSAncestorIndex]], once an evaluation has visited the module,
    /// or while a link is traversing it.
    ///
    /// After the evaluation that visited it, this is the depth-first
    /// index of the module's [[CycleRoot]].
    pub fn dfs_ancestor_index(&self) -> Option<u32> {
        if self.visited() || self.status == Status::Linking {
            Some(self.dfs_ancestor_index)
        } else {
            None
        }
    }

    /// [[CycleRoot]]: the first visited module of this module's strongly
    /// connected component, set when the component finishes its
    /// traversal.
    pub fn cycle_root(&self) -> Option<u32> {
        self.cycle_root
    }

    /// [[AsyncEvaluationOrder]].
    pub fn async_order(&self) -> AsyncOrder {
        self.async_order
    }

    /// [[PendingAsyncDependencies]], once an evaluation has visited the
    /// module.
    pub fn pending_async_deps(&self) -> Option<u32> {
        if self.visited() {
            Some(self.pending_async_deps)
        } else {
            None
        }
    }

    /// Whether an `Evaluate()` call made this module the holder of a
    /// [[TopLevelCapability]], so that [`Host::settle`](super::Host::settle)
    /// is called for it once.
    pub fn has_top_capability(&self) -> bool {
        self.has_top_capability
    }

    fn visited(&self) -> bool {
        matches!(
            self.status,
            Status::Evaluating | Status::EvaluatingAsync | Status::Evaluated
        )
    }

    // a module whose component failed before it finished has no cycle
    // root; it stands for itself
    pub(crate) fn scc_root(&self, me: u32) -> u32 {
        self.cycle_root.unwrap_or(me)
    }
}
