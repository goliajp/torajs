//! A multi-producer single-consumer inbox of messages.
//!
//! The inbox is a stack with an atomic head. Producers push a node with
//! a compare-and-swap; the consumer swaps the whole chain out for an
//! empty one and reverses it into arrival order. Taking the whole chain
//! at once leaves no window for ABA, and only the consumer takes.
//!
//! A node is allocated per delivery and is separate from the message, so
//! one message can be delivered to many inboxes. It holds one count of
//! the message and an opaque target (a channel end or a broadcast
//! registration) together with whatever count the caller keeps on it.
//!
//! Only the consumer thread closes its inbox. A closed inbox has a
//! sentinel in place of the head; if any other thread could close it,
//! the consumer's next swap for an empty chain would wipe the sentinel
//! out. After closing, the consumer takes no more.

use core::alloc::Layout;
use core::fmt;
use core::ptr::{self, NonNull};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering, fence};

use crate::arena::{AllocError, Arena};
use crate::message::Message;

#[repr(C)]
struct Node {
    next: *mut Node,
    target: u64,
    message: *mut u8,
}

/// The head of a closed inbox. Nodes are 8-byte aligned, so this odd
/// address never equals a node.
const CLOSED: *mut Node = ptr::without_provenance_mut(1);

#[repr(C)]
struct Inner {
    head: AtomicPtr<Node>,
    refs: AtomicU32,
}

/// Why a delivery did not happen. The target and the message come back
/// untouched, for the caller to drop as an undelivered message.
#[derive(Debug)]
pub struct Undelivered {
    /// Why.
    pub reason: UndeliveredReason,
    /// The target the delivery was for.
    pub target: u64,
    /// The message, still holding the count the delivery would have
    /// passed on.
    pub message: Message,
}

/// Why a delivery did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndeliveredReason {
    /// The consumer has closed the inbox.
    Closed,
    /// The arena could not provide a node.
    Alloc,
}

/// One counted reference to an inbox.
///
/// Like [`Message`], a handle frees nothing when dropped; give it back
/// with [`Inbox::release`].
pub struct Inbox {
    inner: NonNull<Inner>,
}

// SAFETY: every field is atomic; nodes are handed between threads only
// through the head, with release / acquire ordering.
unsafe impl Send for Inbox {}
// SAFETY: as above.
unsafe impl Sync for Inbox {}

impl fmt::Debug for Inbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Inbox")
            .field("closed", &self.is_closed())
            .finish_non_exhaustive()
    }
}

fn node_layout() -> Layout {
    Layout::new::<Node>()
}

impl Inbox {
    /// A new, empty inbox with a reference count of one.
    pub fn new<A: Arena>(arena: &A) -> Result<Inbox, AllocError> {
        // SAFETY: `Inner` has a non-zero size.
        let p = unsafe { arena.alloc(Layout::new::<Inner>()) } as *mut Inner;
        let inner = NonNull::new(p).ok_or(AllocError)?;
        // SAFETY: the block is fresh and sized for `Inner`.
        unsafe {
            ptr::write(
                p,
                Inner {
                    head: AtomicPtr::new(ptr::null_mut()),
                    refs: AtomicU32::new(1),
                },
            )
        };
        Ok(Inbox { inner })
    }

    fn inner(&self) -> &Inner {
        // SAFETY: a handle keeps the inbox alive.
        unsafe { self.inner.as_ref() }
    }

    /// Takes another reference.
    pub fn retain(&self) -> Inbox {
        // Relaxed: derived from a reference that keeps the inbox alive.
        self.inner().refs.fetch_add(1, Ordering::Relaxed);
        Inbox { inner: self.inner }
    }

    /// Whether the consumer has closed the inbox. Exact on the consumer
    /// thread; elsewhere a hint that may lag.
    pub fn is_closed(&self) -> bool {
        // Relaxed: only the consumer writes the sentinel, and the
        // consumer reads its own write.
        self.inner().head.load(Ordering::Relaxed) == CLOSED
    }

    /// Delivers `message` for `target`, passing on the message's count.
    /// Any thread may push.
    ///
    /// # Safety
    ///
    /// `arena` is the arena the inbox came from: the consumer frees the
    /// node with that arena.
    pub unsafe fn push<A: Arena>(
        &self,
        arena: &A,
        target: u64,
        message: Message,
    ) -> Result<(), Undelivered> {
        let undelivered = |reason, message| Undelivered {
            reason,
            target,
            message,
        };
        // Relaxed: a stale head only makes the compare-and-swap fail and
        // retry; this early check just skips the allocation.
        if self.inner().head.load(Ordering::Relaxed) == CLOSED {
            return Err(undelivered(UndeliveredReason::Closed, message));
        }
        // SAFETY: `Node` has a non-zero size.
        let node = unsafe { arena.alloc(node_layout()) } as *mut Node;
        if node.is_null() {
            return Err(undelivered(UndeliveredReason::Alloc, message));
        }
        let msg = message.into_raw();
        // SAFETY: the node is fresh and sized for `Node`.
        unsafe {
            ptr::write(
                node,
                Node {
                    next: ptr::null_mut(),
                    target,
                    message: msg,
                },
            )
        };
        let head = &self.inner().head;
        let mut cur = head.load(Ordering::Relaxed);
        loop {
            if cur == CLOSED {
                // SAFETY: the node was never published, and `msg` came
                // from `into_raw` above.
                unsafe { arena.dealloc(node as *mut u8, node_layout()) };
                // SAFETY: as above.
                let message = unsafe { Message::from_raw(msg) };
                return Err(undelivered(UndeliveredReason::Closed, message));
            }
            // SAFETY: the node is not yet visible to any other thread.
            unsafe { (*node).next = cur };
            // success Release: publishes the node's fields and the
            // message to the consumer's acquiring swap. failure Relaxed:
            // the loop only retries with the head it saw.
            match head.compare_exchange_weak(cur, node, Ordering::Release, Ordering::Relaxed) {
                Ok(_) => return Ok(()),
                Err(seen) => cur = seen,
            }
        }
    }

    /// Hands every message delivered so far to `f`, in arrival order per
    /// producer, with its target. Returns how many. Only the consumer
    /// calls this, and not after [`Inbox::close`].
    ///
    /// # Safety
    ///
    /// `arena` is the arena the inbox came from, which every push used
    /// for its node.
    pub unsafe fn drain<A: Arena>(&self, arena: &A, f: impl FnMut(u64, Message)) -> usize {
        let head = &self.inner().head;
        // Relaxed: only this thread writes the sentinel.
        if head.load(Ordering::Relaxed) == CLOSED {
            return 0;
        }
        // Acquire: pairs with each push's release, so the nodes and the
        // messages they carry are fully visible.
        let chain = head.swap(ptr::null_mut(), Ordering::Acquire);
        // SAFETY: the chain was swapped out, so this thread owns it, and
        // the caller vouches that its nodes came from `arena`.
        unsafe { Self::deliver(arena, chain, f) }
    }

    /// Closes the inbox and hands what was still in it to `f`, which
    /// drops those messages as undelivered. Pushes from now on fail with
    /// [`UndeliveredReason::Closed`]. Only the consumer calls this, once.
    ///
    /// # Safety
    ///
    /// `arena` is the arena the inbox came from, which every push used
    /// for its node.
    pub unsafe fn close<A: Arena>(&self, arena: &A, f: impl FnMut(u64, Message)) -> usize {
        // AcqRel: acquire takes the remaining chain like `drain`; release
        // orders the close before every push that sees the sentinel.
        let chain = self.inner().head.swap(CLOSED, Ordering::AcqRel);
        if chain == CLOSED {
            return 0;
        }
        // SAFETY: as in `drain`.
        unsafe { Self::deliver(arena, chain, f) }
    }

    /// Reverses an owned chain into arrival order, frees its nodes and
    /// hands each delivery to `f`.
    ///
    /// # Safety
    ///
    /// The calling thread owns `chain`, a null-terminated list of nodes
    /// allocated from `arena`.
    unsafe fn deliver<A: Arena>(
        arena: &A,
        mut chain: *mut Node,
        mut f: impl FnMut(u64, Message),
    ) -> usize {
        let mut fifo: *mut Node = ptr::null_mut();
        while !chain.is_null() {
            // SAFETY: an owned node.
            let next = unsafe { (*chain).next };
            // SAFETY: as above.
            unsafe { (*chain).next = fifo };
            fifo = chain;
            chain = next;
        }
        let mut n = 0;
        while !fifo.is_null() {
            // SAFETY: an owned node, read once and freed.
            let Node {
                next,
                target,
                message,
            } = unsafe { ptr::read(fifo) };
            // SAFETY: the node came from `arena`.
            unsafe { arena.dealloc(fifo as *mut u8, node_layout()) };
            // SAFETY: the node held the count `push` passed on.
            f(target, unsafe { Message::from_raw(message) });
            n += 1;
            fifo = next;
        }
        n
    }

    /// Gives back this reference. The last one frees the inbox, first
    /// handing anything still in it to `f`, which drops those messages as
    /// undelivered.
    ///
    /// # Safety
    ///
    /// `arena` is the arena the inbox and every node pushed to it came
    /// from.
    pub unsafe fn release<A: Arena>(self, arena: &A, f: impl FnMut(u64, Message)) {
        // Release / Acquire: every holder's pushes happen before the free.
        if self.inner().refs.fetch_sub(1, Ordering::Release) != 1 {
            return;
        }
        fence(Ordering::Acquire);
        // no other reference is left, so no push can race with this
        let chain = self.inner().head.swap(ptr::null_mut(), Ordering::Relaxed);
        if chain != CLOSED {
            // SAFETY: the last reference owns whatever is left.
            unsafe { Self::deliver(arena, chain, f) };
        }
        // SAFETY: the block came from `arena` sized for `Inner`.
        unsafe { arena.dealloc(self.inner.as_ptr() as *mut u8, Layout::new::<Inner>()) };
    }

    /// Gives up the handle without touching the count.
    pub fn into_raw(self) -> *mut u8 {
        self.inner.as_ptr() as *mut u8
    }

    /// Takes back a handle given up by [`Inbox::into_raw`].
    ///
    /// # Safety
    ///
    /// `p` came from `into_raw`, and that reference has not been taken
    /// back before.
    pub unsafe fn from_raw(p: *mut u8) -> Inbox {
        Inbox {
            // SAFETY: `into_raw` never returns null.
            inner: unsafe { NonNull::new_unchecked(p as *mut Inner) },
        }
    }
}
