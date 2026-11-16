use super::*;

const EMFILE: i64 = 24;
const EBADF: i64 = 9;

fn accepted(p: &Handle) -> Vec<i32> {
    p.log()
        .iter()
        .filter(|&&r| r >= 0)
        .map(|&r| r as i32)
        .collect()
}

#[test]
fn each_waiting_connection_is_accepted_once() {
    let q = queue();
    let (lfd, port) = tcp_listener();
    let p = probe(q, lfd);
    unsafe { (*q).accept(p.rec(), lfd) };
    assert_eq!(turn(q, 0), 0);
    let clients: Vec<i32> = (0..3).map(|_| tcp_connect(port)).collect();
    turn_until(q, 20, || p.log().len() == 3);
    let conns = accepted(&p);
    assert_eq!(conns.len(), 3);
    assert_eq!(turn(q, 0), 0);
    unsafe { (*q).close(p.rec()) };
    close_all(&clients);
    close_all(&conns);
    close_all(&[lfd]);
    free(q);
}

#[test]
fn an_accept_failure_pauses_the_record_until_it_is_resumed() {
    let q = queue();
    let (lfd, port) = tcp_listener();
    let p = probe(q, lfd);
    unsafe { (*q).accept(p.rec(), lfd) };
    assert_eq!(turn(q, 0), 0);
    let mut lim = [0u64; 2];
    assert_eq!(unsafe { getrlimit(os::RLIMIT_NOFILE, &mut lim) }, 0);
    let client = tcp_connect(port);
    // the lowest free descriptor becomes the limit: accept cannot get one
    let free_fd = torajs_syscall::spawn::dev_null().unwrap();
    torajs_syscall::close(free_fd).unwrap();
    let low = [free_fd as u64, lim[1]];
    assert_eq!(unsafe { setrlimit(os::RLIMIT_NOFILE, &low) }, 0);
    turn_until(q, 5, || !p.log().is_empty());
    assert_eq!(unsafe { setrlimit(os::RLIMIT_NOFILE, &lim) }, 0);
    assert_eq!(p.log(), [-EMFILE]);
    // paused: the connection waits, no new readiness reports it
    assert_eq!(turn(q, 0), 0);
    unsafe { (*q).resume(p.rec()) };
    let late = tcp_connect(port);
    // Linux leaves the connection whose accept failed in the queue; XNU
    // has already taken it off and dropped it, so only the late one is
    // there to accept
    let expect = if cfg!(target_os = "macos") { 1 } else { 2 };
    turn_until(q, 5, || accepted(&p).len() == expect);
    assert_eq!(turn(q, 0), 0);
    let conns = accepted(&p);
    assert_eq!(conns.len(), expect);
    unsafe { (*q).close(p.rec()) };
    close_all(&conns);
    close_all(&[client, late, lfd]);
    free(q);
}

#[test]
fn a_full_pipe_reports_writable_once_after_the_reader_drains_it() {
    let q = queue();
    let [r, w] = nb_pipe();
    let filler = vec![0u8; 1 << 16];
    while send_some(w, &filler) > 0 {}
    let p = probe(q, w);
    unsafe { (*q).writable(p.rec(), w) };
    assert_eq!(turn(q, 0), 0);
    assert!(p.log().is_empty());
    let mut buf = vec![0u8; 1 << 16];
    while unsafe { torajs_syscall::read(r, &mut buf) }.is_ok_and(|n| n > 0) {}
    turn_until(q, 5, || !p.log().is_empty());
    assert_eq!(p.log(), [0]);
    // one-shot: nothing more until asked again
    assert_eq!(turn(q, 0), 0);
    unsafe { (*q).writable(p.rec(), w) };
    unsafe { (*q).writable(p.rec(), w) };
    turn_until(q, 5, || p.log().len() == 2);
    assert_eq!(p.log(), [0, 0]);
    assert_eq!(turn(q, 0), 0);
    unsafe { (*q).close(p.rec()) };
    close_all(&[r, w]);
    free(q);
}

#[test]
fn a_closed_record_never_hears_about_a_descriptor_that_reuses_its_number() {
    let q = queue();
    // A is closed with its registration still in the change table
    let [r1, w1] = nb_pipe();
    let a = probe(q, r1);
    unsafe {
        (*q).recv(a.rec(), r1);
        (*q).close(a.rec());
    }
    assert!(unsafe { (*q).is_idle() });
    close_all(&[r1, w1]);
    let [r2, w2] = nb_pipe();
    assert_eq!(r2, r1, "the number is reused");
    put(w2, b"x");
    assert_eq!(turn(q, 100), 0);
    assert!(a.log().is_empty());
    // B is closed after its registration reached the kernel
    let b = probe(q, r2);
    unsafe { (*q).recv(b.rec(), r2) };
    turn_until(q, 3, || b.log() == [1]);
    unsafe { (*q).close(b.rec()) };
    close_all(&[r2, w2]);
    let [r3, w3] = nb_pipe();
    assert_eq!(r3, r1);
    let c = probe(q, r3);
    unsafe { (*q).recv(c.rec(), r3) };
    put(w3, b"yz");
    turn_until(q, 3, || c.log() == [2]);
    assert!(a.log().is_empty());
    assert_eq!(b.log(), [1]);
    unsafe { (*q).close(c.rec()) };
    close_all(&[r3, w3]);
    free(q);
}

#[test]
fn more_registrations_than_the_change_table_holds_all_arrive() {
    let q = queue();
    let pipes: Vec<[i32; 2]> = (0..70).map(|_| nb_pipe()).collect();
    let probes: Vec<Handle> = pipes.iter().map(|p| probe(q, p[0])).collect();
    let bad = probe(q, 9999);
    for (p, fds) in probes.iter().zip(&pipes) {
        unsafe { (*q).recv(p.rec(), fds[0]) };
        if fds[0] == pipes[30][0] {
            unsafe { (*q).recv(bad.rec(), 9999) };
        }
    }
    for fds in &pipes {
        put(fds[1], b"ok");
    }
    turn_until(q, 10, || {
        probes.iter().all(|p| p.log() == [2]) && !bad.log().is_empty()
    });
    assert_eq!(bad.log(), [-EBADF]);
    for p in probes.iter() {
        unsafe { (*q).close(p.rec()) };
    }
    unsafe { (*q).close(bad.rec()) };
    assert!(unsafe { (*q).is_idle() });
    for fds in &pipes {
        close_all(fds);
    }
    free(q);
}

#[test]
fn a_turn_with_nothing_registered_sleeps_for_its_limit() {
    let q = queue();
    let before = Instant::now();
    assert_eq!(turn(q, 50), 0);
    assert!(elapsed_ms(before) >= 40);
    assert!(unsafe { (*q).is_idle() });
    free(q);
}
