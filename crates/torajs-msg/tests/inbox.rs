//! The inbox: order, closing, and many producers.
//!
//! Every inbox here is pushed to, drained, closed and released with the
//! arena it was created from, which is what the unsafe calls require.

mod common;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use common::TestArena;
use torajs_msg::record::Str;
use torajs_msg::{Inbox, Message, MessageWriter, Record, Release, UndeliveredReason};

#[derive(Debug, Default)]
struct Count {
    blocks: AtomicUsize,
    ports: AtomicUsize,
}

impl Release for Count {
    fn shared_block(&self, _: u64) {
        self.blocks.fetch_add(1, Ordering::SeqCst);
    }
    fn port(&self, _: u64, _: u8) {
        self.ports.fetch_add(1, Ordering::SeqCst);
    }
}

/// A message whose one record is the number `id`, holding one shared
/// block so that every free is counted.
fn msg(arena: &TestArena, rel: &Count, id: u64) -> Message {
    let mut w = MessageWriter::new(arena, rel).unwrap();
    w.push_shared_block(id).unwrap();
    w.records().number(id as f64).unwrap();
    w.finish().unwrap()
}

fn id_of(m: &Message) -> u64 {
    match m.reader().next() {
        Ok(Some(Record::Number(n))) => n as u64,
        other => panic!("{other:?}"),
    }
}

/// Reads the id and gives the message back.
fn consume(arena: &TestArena, rel: &Count, m: Message) -> u64 {
    let id = id_of(&m);
    // SAFETY: every message here comes from `arena`.
    unsafe { m.release(arena, rel) };
    id
}

#[test]
fn delivers_in_arrival_order() {
    let (arena, rel) = (TestArena::default(), Count::default());
    let inbox = Inbox::new(&arena).unwrap();
    for i in 0..5 {
        // SAFETY: the inbox came from `arena`.
        unsafe { inbox.push(&arena, 100 + i, msg(&arena, &rel, i)) }.unwrap();
    }
    let mut got = Vec::new();
    // SAFETY: as above.
    let n = unsafe { inbox.drain(&arena, |t, m| got.push((t, consume(&arena, &rel, m)))) };
    assert_eq!(n, 5);
    assert_eq!(got, [(100, 0), (101, 1), (102, 2), (103, 3), (104, 4)]);
    // SAFETY: as above.
    assert_eq!(unsafe { inbox.drain(&arena, |_, _| panic!()) }, 0);
    // SAFETY: as above.
    unsafe { inbox.push(&arena, 7, msg(&arena, &rel, 7)) }.unwrap();
    // SAFETY: as above.
    let n = unsafe { inbox.drain(&arena, |t, m| got.push((t, consume(&arena, &rel, m)))) };
    assert_eq!((n, got[5]), (1, (7, 7)));
    // SAFETY: as above.
    unsafe { inbox.release(&arena, |_, _| panic!()) };
    assert_eq!(rel.blocks.load(Ordering::SeqCst), 6);
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn closing_drops_what_is_left_and_refuses_later_pushes() {
    let (arena, rel) = (TestArena::default(), Count::default());
    let inbox = Inbox::new(&arena).unwrap();
    let producer = inbox.retain();
    // SAFETY: the inbox came from `arena`.
    unsafe { producer.push(&arena, 1, msg(&arena, &rel, 1)) }.unwrap();
    // SAFETY: as above.
    unsafe { producer.push(&arena, 2, msg(&arena, &rel, 2)) }.unwrap();
    let mut dropped = Vec::new();
    assert!(!inbox.is_closed());
    // SAFETY: as above.
    let n = unsafe { inbox.close(&arena, |t, m| dropped.push((t, consume(&arena, &rel, m)))) };
    assert_eq!((n, dropped), (2, vec![(1, 1), (2, 2)]));
    assert!(inbox.is_closed());
    // SAFETY: as above.
    let err = unsafe { producer.push(&arena, 3, msg(&arena, &rel, 3)) }.unwrap_err();
    assert_eq!((err.reason, err.target), (UndeliveredReason::Closed, 3));
    assert_eq!(consume(&arena, &rel, err.message), 3);
    // SAFETY: as above.
    assert_eq!(unsafe { inbox.drain(&arena, |_, _| panic!()) }, 0);
    // SAFETY: as above.
    assert_eq!(unsafe { inbox.close(&arena, |_, _| panic!()) }, 0);
    // SAFETY: as above.
    unsafe { inbox.release(&arena, |_, _| panic!()) };
    // SAFETY: as above.
    unsafe { producer.release(&arena, |_, _| panic!()) };
    assert_eq!(rel.blocks.load(Ordering::SeqCst), 3);
    assert_eq!(arena.live(), (0, 0));
}

/// A message holding one entry of each kind, referenced from the records.
fn three_kinds(arena: &TestArena, rel: &Count) -> Message {
    let mut w = MessageWriter::new(arena, rel).unwrap();
    let bytes = w.push_bytes_slot().unwrap();
    let block = w.push_shared_block(0xb10c).unwrap();
    let port = w.push_port(0xc4a1, 1).unwrap();
    let r = w.records();
    r.object_begin().unwrap();
    r.string(Str::Latin1(b"buf")).unwrap();
    r.transfer(bytes).unwrap();
    r.string(Str::Latin1(b"sab")).unwrap();
    r.transfer(block).unwrap();
    r.string(Str::Latin1(b"port")).unwrap();
    r.transfer(port).unwrap();
    r.end().unwrap();
    w.fill_bytes(bytes, &[1, 2, 3], Some(8)).unwrap();
    w.finish().unwrap()
}

#[test]
fn closing_on_a_queued_message_with_every_entry_kind_releases_each_once() {
    let (arena, rel) = (TestArena::default(), Count::default());
    let inbox = Inbox::new(&arena).unwrap();
    // SAFETY: the inbox came from `arena`.
    unsafe { inbox.push(&arena, 1, three_kinds(&arena, &rel)) }.unwrap();
    let mut dropped = Vec::new();
    // SAFETY: as above.
    let n = unsafe { inbox.close(&arena, |t, m| dropped.push((t, m))) };
    assert_eq!(n, 1);
    for (t, m) in dropped {
        assert_eq!(t, 1);
        // SAFETY: the message came from `arena`.
        unsafe { m.release(&arena, &rel) };
    }
    assert_eq!(rel.blocks.load(Ordering::SeqCst), 1);
    assert_eq!(rel.ports.load(Ordering::SeqCst), 1);
    // SAFETY: as above.
    unsafe { inbox.release(&arena, |_, _| panic!()) };
    // the copied bytes went with the message block
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn the_last_release_drops_undelivered_messages() {
    let (arena, rel) = (TestArena::default(), Count::default());
    let inbox = Inbox::new(&arena).unwrap();
    for i in 0..3 {
        // SAFETY: the inbox came from `arena`.
        unsafe { inbox.push(&arena, i, msg(&arena, &rel, i)) }.unwrap();
    }
    let other = inbox.retain();
    // SAFETY: as above.
    unsafe { other.release(&arena, |_, _| panic!()) };
    let mut dropped = Vec::new();
    // SAFETY: as above.
    unsafe { inbox.release(&arena, |t, m| dropped.push((t, consume(&arena, &rel, m)))) };
    assert_eq!(dropped, [(0, 0), (1, 1), (2, 2)]);
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn a_node_the_arena_cannot_give_hands_the_message_back() {
    let rel = Count::default();
    let arena = TestArena::default();
    let m = msg(&arena, &rel, 9);
    let tight = TestArena::failing_after(1);
    let inbox = Inbox::new(&tight).unwrap();
    // SAFETY: the inbox came from `tight`.
    let err = unsafe { inbox.push(&tight, 5, m) }.unwrap_err();
    assert_eq!((err.reason, err.target), (UndeliveredReason::Alloc, 5));
    assert_eq!(consume(&arena, &rel, err.message), 9);
    // SAFETY: as above.
    unsafe { inbox.release(&tight, |_, _| panic!()) };
    assert_eq!(arena.live(), (0, 0));
    assert_eq!(tight.live(), (0, 0));
}

#[test]
fn one_message_delivered_to_many_inboxes_is_freed_once() {
    let (arena, rel) = (TestArena::default(), Count::default());
    let inboxes: Vec<Inbox> = (0..4).map(|_| Inbox::new(&arena).unwrap()).collect();
    let m = msg(&arena, &rel, 42);
    for (i, ib) in inboxes.iter().enumerate() {
        // SAFETY: the inbox came from `arena`.
        unsafe { ib.push(&arena, i as u64, m.retain()) }.unwrap();
    }
    // SAFETY: the message came from `arena`.
    unsafe { m.release(&arena, &rel) };
    for (i, ib) in inboxes.into_iter().enumerate() {
        assert_eq!(rel.blocks.load(Ordering::SeqCst), 0);
        // SAFETY: the inbox came from `arena`.
        let n = unsafe {
            ib.drain(&arena, |t, m| {
                assert_eq!((t, consume(&arena, &rel, m)), (i as u64, 42));
            })
        };
        assert_eq!(n, 1);
        // SAFETY: as above.
        unsafe { ib.release(&arena, |_, _| panic!()) };
    }
    assert_eq!(rel.blocks.load(Ordering::SeqCst), 1);
    assert_eq!(arena.live(), (0, 0));
}

const PRODUCERS: u64 = 8;
const PER_PRODUCER: u64 = 100_000;

#[test]
fn many_producers_keep_their_own_order() {
    let (arena, rel) = (TestArena::default(), Count::default());
    let inbox = Inbox::new(&arena).unwrap();
    let total = (PRODUCERS * PER_PRODUCER) as usize;
    let mut next = vec![0u64; PRODUCERS as usize];
    std::thread::scope(|s| {
        for p in 0..PRODUCERS {
            let (arena, rel, ib) = (&arena, &rel, inbox.retain());
            s.spawn(move || {
                for i in 0..PER_PRODUCER {
                    let m = msg(arena, rel, p * PER_PRODUCER + i);
                    // SAFETY: the inbox came from `arena`.
                    unsafe { ib.push(arena, p, m) }.unwrap();
                }
                // SAFETY: as above.
                unsafe { ib.release(arena, |_, _| panic!()) };
            });
        }
        let mut seen = 0;
        while seen < total {
            // SAFETY: the inbox came from `arena`.
            seen += unsafe {
                inbox.drain(&arena, |p, m| {
                    let id = consume(&arena, &rel, m);
                    assert_eq!(id, p * PER_PRODUCER + next[p as usize], "producer {p}");
                    next[p as usize] += 1;
                })
            };
            std::hint::spin_loop();
        }
    });
    assert!(next.iter().all(|&n| n == PER_PRODUCER));
    // SAFETY: the inbox came from `arena`.
    unsafe { inbox.release(&arena, |_, _| panic!()) };
    assert_eq!(rel.blocks.load(Ordering::SeqCst), total);
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn a_close_racing_pushes_reads_or_drops_each_message_once() {
    const RACERS: u64 = 4;
    const EACH: u64 = 50_000;
    // one more producer pushes until it is refused, so every round has a
    // push that meets the closed inbox whatever the scheduling
    const ENDLESS: u64 = RACERS;
    const ENDLESS_BASE: u64 = RACERS * EACH;
    for round in 0..4 {
        let (arena, rel) = (TestArena::default(), Count::default());
        let inbox = Inbox::new(&arena).unwrap();
        let hits: Vec<AtomicUsize> = (0..RACERS * EACH).map(|_| AtomicUsize::new(0)).collect();
        let started = AtomicBool::new(false);
        let (mut read, mut dropped) = (0usize, 0usize);
        let refused = AtomicUsize::new(0);
        let endless_pushed = AtomicUsize::new(0);
        let endless_refused_id = AtomicUsize::new(usize::MAX);
        // the endless producer's ids the consumer has seen, in order
        let mut endless_next = 0u64;
        std::thread::scope(|s| {
            for p in 0..RACERS {
                let (arena, rel, ib) = (&arena, &rel, inbox.retain());
                let (hits, refused) = (&hits, &refused);
                s.spawn(move || {
                    for i in 0..EACH {
                        let id = p * EACH + i;
                        // SAFETY: the inbox came from `arena`.
                        if let Err(e) = unsafe { ib.push(arena, p, msg(arena, rel, id)) } {
                            assert_eq!(e.reason, UndeliveredReason::Closed);
                            hits[consume(arena, rel, e.message) as usize]
                                .fetch_add(1, Ordering::SeqCst);
                            refused.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                    // SAFETY: as above.
                    unsafe { ib.release(arena, |_, _| panic!()) };
                });
            }
            {
                let (arena, rel, ib) = (&arena, &rel, inbox.retain());
                let (started, pushed, refused_id) =
                    (&started, &endless_pushed, &endless_refused_id);
                s.spawn(move || {
                    started.store(true, Ordering::SeqCst);
                    for i in 0.. {
                        let m = msg(arena, rel, ENDLESS_BASE + i);
                        pushed.fetch_add(1, Ordering::SeqCst);
                        // SAFETY: the inbox came from `arena`.
                        if let Err(e) = unsafe { ib.push(arena, ENDLESS, m) } {
                            assert_eq!(e.reason, UndeliveredReason::Closed);
                            let id = consume(arena, rel, e.message) - ENDLESS_BASE;
                            refused_id.store(id as usize, Ordering::SeqCst);
                            break;
                        }
                    }
                    // SAFETY: as above.
                    unsafe { ib.release(arena, |_, _| panic!()) };
                });
            }
            let mut take = |p: u64, m: Message| {
                let id = consume(&arena, &rel, m);
                if p == ENDLESS {
                    assert_eq!(id, ENDLESS_BASE + endless_next);
                    endless_next += 1;
                } else {
                    hits[id as usize].fetch_add(1, Ordering::SeqCst);
                }
            };
            while !started.load(Ordering::SeqCst) {
                std::hint::spin_loop();
            }
            // read a varying number of messages, then close mid-stream
            while read < (round + 1) * 100 {
                // SAFETY: the inbox came from `arena`.
                read += unsafe { inbox.drain(&arena, &mut take) };
            }
            // SAFETY: as above.
            dropped = unsafe { inbox.close(&arena, &mut take) };
        });
        let refused = refused.load(Ordering::SeqCst);
        let pushed = endless_pushed.load(Ordering::SeqCst);
        // the endless producer stopped at its first refusal, and the
        // consumer saw every one of its messages before that, once
        assert!(pushed > 0);
        assert_eq!(endless_refused_id.load(Ordering::SeqCst), pushed - 1);
        assert_eq!(endless_next, pushed as u64 - 1);
        assert_eq!(
            read + dropped + refused + 1,
            (RACERS * EACH) as usize + pushed
        );
        assert!(hits.iter().all(|h| h.load(Ordering::SeqCst) == 1));
        // SAFETY: the inbox came from `arena`.
        unsafe { inbox.release(&arena, |_, _| panic!()) };
        assert_eq!(
            rel.blocks.load(Ordering::SeqCst),
            (RACERS * EACH) as usize + pushed
        );
        assert_eq!(arena.live(), (0, 0));
    }
}
