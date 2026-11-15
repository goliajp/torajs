use super::*;

#[test]
fn a_batch_larger_than_the_buffer_arrives_in_buffer_sized_pieces() {
    let q = queue();
    let (client, server) = tcp_pair();
    let sent = pattern(200_000);
    send_all(client, &sent);
    settle();
    let p = probe(q, server);
    unsafe { (*q).recv(p.rec(), server) };
    turn_until(q, 50, || p.data_len() == sent.len());
    assert_eq!(p.data(), sent);
    assert!(p.log().iter().all(|&n| n > 0 && n as usize <= BUF_LEN));
    if KQ {
        // every read returned bytes: the amount the kernel reported was
        // read and nothing was spent on hearing EAGAIN
        assert_eq!(reads(q), p.log().len());
    }
    assert_eq!(turn(q, 0), 0);
    unsafe { (*q).close(p.rec()) };
    close_all(&[client, server]);
    free(q);
}

#[test]
fn more_than_read_max_in_one_turn_continues_in_the_next() {
    let q = queue();
    let (client, server) = big_pair();
    let sent = pattern(600_000);
    let mut at = send_some(client, &sent);
    settle();
    let p = probe(q, server);
    unsafe { (*q).recv(p.rec(), server) };
    turn(q, 1000);
    assert_eq!(p.data_len(), READ_MAX, "first turn");
    // the rest waits on the continuation list: the next turn does not
    // block even with a long limit and no new readiness
    let before = Instant::now();
    turn(q, 5000);
    assert!(elapsed_ms(before) < 1000, "{} ms", elapsed_ms(before));
    assert!(p.data_len() > READ_MAX);
    while p.data_len() < sent.len() {
        at += send_some(client, &sent[at..]);
        let had = p.data_len();
        turn(q, 1000);
        assert!(p.data_len() - had <= READ_MAX);
    }
    assert_eq!(p.data(), sent);
    unsafe { (*q).close(p.rec()) };
    close_all(&[client, server]);
    free(q);
}

#[test]
fn end_of_stream_after_data_ends_without_another_read() {
    let q = queue();
    let [r, w] = nb_pipe();
    put(w, b"abc");
    torajs_syscall::close(w).unwrap();
    let p = probe(q, r);
    unsafe { (*q).recv(p.rec(), r) };
    turn_until(q, 5, || p.log().last() == Some(&0));
    assert_eq!(p.log(), [3, 0]);
    assert_eq!(p.data(), b"abc");
    if KQ {
        // EV_EOF with data 3: one read takes it, the end needs none
        assert_eq!(reads(q), 1);
    }
    assert_eq!(turn(q, 0), 0);
    assert_eq!(p.log(), [3, 0]);
    unsafe { (*q).close(p.rec()) };
    assert!(unsafe { (*q).is_idle() });
    close_all(&[r]);
    free(q);
}

#[test]
fn a_reset_reports_the_socket_error() {
    let q = queue();
    let (client, server) = tcp_pair();
    let p = probe(q, server);
    unsafe { (*q).recv(p.rec(), server) };
    assert_eq!(turn(q, 0), 0);
    let linger = [1i32, 0i32];
    let r = unsafe {
        setsockopt(
            client,
            os::SOL_SOCKET,
            os::SO_LINGER,
            linger.as_ptr().cast(),
            8,
        )
    };
    assert_eq!(r, 0);
    torajs_syscall::close(client).unwrap();
    turn_until(q, 5, || !p.log().is_empty());
    let reset = torajs_syscall::net::ECONNRESET as i64;
    assert_eq!(p.log(), [-reset]);
    if KQ {
        // the error came in fflags next to EV_EOF
        assert_eq!(reads(q), 0);
    }
    assert_eq!(turn(q, 0), 0);
    unsafe { (*q).close(p.rec()) };
    close_all(&[server]);
    free(q);
}

fn drain_rest(p: &mut Probe, _res: i64) {
    p.hook = None;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match unsafe { torajs_syscall::read(p.fd, &mut buf) } {
            Ok(n) if n > 0 => {}
            _ => return,
        }
    }
}

#[test]
fn eagain_stops_the_reading_and_later_data_still_arrives() {
    let q = queue();
    let (client, server) = tcp_pair();
    send_all(client, &pattern(100_000));
    settle();
    let p = probe(q, server);
    // the first completion empties the socket behind the queue's back,
    // so the amount it was told is no longer there
    p.set_hook(Some(drain_rest));
    unsafe { (*q).recv(p.rec(), server) };
    turn(q, 1000);
    assert_eq!(p.log(), [BUF_LEN as i64]);
    assert_eq!(reads(q), 2, "one read with data, one answering EAGAIN");
    send_all(client, b"more!");
    turn_until(q, 5, || p.log().len() == 2);
    assert_eq!(p.log()[1], 5);
    assert_eq!(&p.data()[BUF_LEN..], b"more!");
    unsafe { (*q).close(p.rec()) };
    close_all(&[client, server]);
    free(q);
}

fn pause_self(p: &mut Probe, _res: i64) {
    unsafe { (*p.q).pause(&raw mut p.rec) };
}

#[test]
fn a_paused_record_keeps_its_readiness_until_resumed() {
    let q = queue();
    let [r, w] = nb_pipe();
    let p = probe(q, r);
    unsafe {
        (*q).recv(p.rec(), r);
        (*q).pause(p.rec());
    }
    put(w, b"hi");
    assert_eq!(turn(q, 0), 0);
    assert_eq!(turn(q, 0), 0);
    assert!(p.log().is_empty());
    unsafe { (*q).resume(p.rec()) };
    turn_until(q, 3, || p.log() == [2]);
    assert_eq!(p.data(), b"hi");
    unsafe { (*q).close(p.rec()) };
    close_all(&[r, w]);
    free(q);
}

#[test]
fn a_pause_from_the_callback_holds_the_rest_of_the_batch() {
    let q = queue();
    let (client, server) = tcp_pair();
    let sent = pattern(100_000);
    send_all(client, &sent);
    settle();
    let p = probe(q, server);
    p.set_hook(Some(pause_self));
    unsafe { (*q).recv(p.rec(), server) };
    turn(q, 1000);
    assert_eq!(p.log(), [BUF_LEN as i64]);
    assert_eq!(turn(q, 0), 0);
    p.set_hook(None);
    unsafe { (*q).resume(p.rec()) };
    turn_until(q, 5, || p.data_len() == sent.len());
    assert_eq!(p.data(), sent);
    unsafe { (*q).close(p.rec()) };
    close_all(&[client, server]);
    free(q);
}

#[test]
fn queuing_a_queued_record_again_keeps_the_records_behind_it() {
    let q = queue();
    let [ra, wa] = nb_pipe();
    let [rb, wb] = nb_pipe();
    let a = probe(q, ra);
    let b = probe(q, rb);
    unsafe {
        (*q).push_pending(a.rec());
        (*q).push_pending(b.rec());
        (*q).push_pending(b.rec());
        let mut seen = Vec::new();
        let mut at = (*q).pending;
        while !at.is_null() && seen.len() < 4 {
            seen.push(at);
            at = (*at).next;
        }
        assert_eq!(seen, [b.rec(), a.rec()]);
    }
    close_all(&[ra, wa, rb, wb]);
    free(q);
}
