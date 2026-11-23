//! Messages: entries, reference counts and the release routine.

mod common;

use std::sync::Mutex;

use common::TestArena;
use torajs_msg::record::Str;
use torajs_msg::{Entry, Message, MessageWriter, ReadError, Record, Release, WriteError};

/// Records every holding given back.
#[derive(Debug, Default)]
struct Log {
    blocks: Mutex<Vec<u64>>,
    ports: Mutex<Vec<(u64, u8)>>,
}

impl Release for Log {
    fn shared_block(&self, block: u64) {
        self.blocks.lock().unwrap().push(block);
    }
    fn port(&self, channel: u64, end: u8) {
        self.ports.lock().unwrap().push((channel, end));
    }
}

impl Log {
    fn blocks(&self) -> Vec<u64> {
        self.blocks.lock().unwrap().clone()
    }
    fn ports(&self) -> Vec<(u64, u8)> {
        self.ports.lock().unwrap().clone()
    }
}

/// A message holding one of each entry kind, referenced from the records.
fn three_kinds(arena: &TestArena, log: &Log) -> Message {
    let mut w = MessageWriter::new(arena, log).unwrap();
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
    w.fill_bytes(bytes, &[1, 2, 3, 4, 5], Some(64)).unwrap();
    w.finish().unwrap()
}

#[test]
fn records_and_entries_round_trip() {
    let arena = TestArena::default();
    let log = Log::default();
    let m = three_kinds(&arena, &log);
    assert_eq!(m.entry_count(), 3);
    assert_eq!(
        m.entry(0),
        Ok(Entry::Bytes {
            bytes: &[1, 2, 3, 4, 5],
            max_byte_length: Some(64)
        })
    );
    assert_eq!(m.entry(1), Ok(Entry::SharedBlock(0xb10c)));
    assert_eq!(
        m.entry(2),
        Ok(Entry::Port {
            channel: 0xc4a1,
            end: 1
        })
    );
    assert_eq!(m.entry(3), Err(ReadError::BadEntry { index: 3 }));
    let mut r = m.reader();
    let mut recs = Vec::new();
    while let Some(rec) = r.next().unwrap() {
        recs.push(rec);
    }
    assert_eq!(recs.len(), 8);
    assert_eq!(recs[2], Record::Transfer(0));
    assert_eq!(recs[6], Record::Transfer(2));
    // SAFETY: the message came from `arena`.
    unsafe { m.release(&arena, &log) };
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn the_last_release_gives_back_each_holding_once() {
    let arena = TestArena::default();
    let log = Log::default();
    let m = three_kinds(&arena, &log);
    let others: Vec<Message> = (0..4).map(|_| m.retain()).collect();
    for o in others {
        // SAFETY: the message came from `arena`.
        unsafe { o.release(&arena, &log) };
        assert!(log.blocks().is_empty() && log.ports().is_empty());
    }
    assert!(arena.live().0 >= 2);
    // SAFETY: the message came from `arena`.
    unsafe { m.release(&arena, &log) };
    assert_eq!(log.blocks(), [0xb10c]);
    assert_eq!(log.ports(), [(0xc4a1, 1)]);
    // the copied bytes are freed with the message block
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn a_taken_port_is_not_closed_again() {
    let arena = TestArena::default();
    let log = Log::default();
    let m = three_kinds(&arena, &log);
    // SAFETY: `m` is the only reference.
    assert_eq!(unsafe { m.take_port(2) }, Ok((0xc4a1, 1)));
    // SAFETY: as above.
    let again = unsafe { m.take_port(2) };
    assert_eq!(again, Err(ReadError::BadEntry { index: 2 }));
    // SAFETY: as above.
    let not_a_port = unsafe { m.take_port(1) };
    assert_eq!(not_a_port, Err(ReadError::BadEntry { index: 1 }));
    assert_eq!(m.entry(2), Err(ReadError::BadEntry { index: 2 }));
    // SAFETY: the message came from `arena`.
    unsafe { m.release(&arena, &log) };
    assert_eq!(log.blocks(), [0xb10c]);
    assert!(log.ports().is_empty());
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn an_abandoned_writer_gives_back_what_it_holds() {
    let arena = TestArena::default();
    let log = Log::default();
    {
        let mut w = MessageWriter::new(&arena, &log).unwrap();
        let b = w.push_bytes_slot().unwrap();
        w.push_shared_block(7).unwrap();
        w.push_port(8, 0).unwrap();
        w.fill_bytes(b, &[0; 100], None).unwrap();
        w.records().number(1.0).unwrap();
    }
    assert_eq!(log.blocks(), [7]);
    assert_eq!(log.ports(), [(8, 0)]);
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn unfilled_and_misused_slots_are_refused() {
    let arena = TestArena::default();
    let log = Log::default();
    let mut w = MessageWriter::new(&arena, &log).unwrap();
    assert_eq!(
        w.records().transfer(0).map(|_| ()),
        Err(WriteError::BadTransfer)
    );
    let b = w.push_bytes_slot().unwrap();
    let s = w.push_shared_block(9).unwrap();
    assert_eq!(w.fill_bytes(s, &[1], None), Err(WriteError::BadTransfer));
    assert_eq!(w.fill_bytes(5, &[1], None), Err(WriteError::BadTransfer));
    assert_eq!(
        w.fill_bytes(b, &[1, 2], Some(1)),
        Err(WriteError::MaxBelowLength)
    );
    assert_eq!(
        w.records().transfer(2).map(|_| ()),
        Err(WriteError::BadTransfer)
    );
    w.records().transfer(b).unwrap();
    assert_eq!(w.finish().map(|_| ()), Err(WriteError::BadTransfer));
    assert_eq!(log.blocks(), [9]);
    assert_eq!(arena.live(), (0, 0));

    let mut w = MessageWriter::new(&arena, &log).unwrap();
    let b = w.push_bytes_slot().unwrap();
    w.fill_bytes(b, &[], None).unwrap();
    assert_eq!(w.fill_bytes(b, &[1], None), Err(WriteError::BadTransfer));
    let m = w.finish().unwrap();
    assert_eq!(
        m.entry(0),
        Ok(Entry::Bytes {
            bytes: &[],
            max_byte_length: None
        })
    );
    // SAFETY: the message came from `arena`.
    unsafe { m.release(&arena, &log) };
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn a_message_without_entries_is_one_block() {
    let arena = TestArena::default();
    let log = Log::default();
    let mut w = MessageWriter::new(&arena, &log).unwrap();
    w.records().string(Str::Latin1(b"abc")).unwrap();
    let m = w.finish().unwrap();
    assert_eq!(arena.live().0, 1);
    assert_eq!(m.entry_count(), 0);
    let raw = m.into_raw();
    // SAFETY: `raw` came from `into_raw` once.
    let m = unsafe { Message::from_raw(raw) };
    assert_eq!(m.records().len(), 1 + 1 + 4 + 3);
    // SAFETY: the message came from `arena`.
    unsafe { m.release(&arena, &log) };
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn a_failed_push_gives_the_holding_back_at_once() {
    // the record block takes the first allocation; the entry table's
    // first allocation fails
    let arena = TestArena::failing_after(1);
    let log = Log::default();
    let mut w = MessageWriter::new(&arena, &log).unwrap();
    assert_eq!(w.push_shared_block(3), Err(WriteError::Alloc));
    assert_eq!(w.push_port(4, 1), Err(WriteError::Alloc));
    assert_eq!(log.blocks(), [3]);
    assert_eq!(log.ports(), [(4, 1)]);
    drop(w);
    assert_eq!(log.blocks(), [3]);
    assert_eq!(arena.live(), (0, 0));
}

#[test]
fn releases_race_to_exactly_one_free() {
    let arena = TestArena::default();
    let log = Log::default();
    for _ in 0..200 {
        let m = three_kinds(&arena, &log);
        let handles: Vec<Message> = (0..8).map(|_| m.retain()).collect();
        // SAFETY: the message came from `arena`.
        unsafe { m.release(&arena, &log) };
        std::thread::scope(|s| {
            for h in handles {
                let (arena, log) = (&arena, &log);
                // SAFETY: the message came from `arena`.
                s.spawn(move || unsafe { h.release(arena, log) });
            }
        });
    }
    assert_eq!(log.blocks().len(), 200);
    assert_eq!(log.ports().len(), 200);
    assert_eq!(arena.live(), (0, 0));
}
