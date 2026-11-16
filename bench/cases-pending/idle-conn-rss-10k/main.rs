// different: blocking std::net, connect and accept in lockstep on one
// thread; std cannot raise RLIMIT_NOFILE, so 2n descriptors must fit
// the limit the shell gives (`ulimit -n`)
use std::env;
use std::net::{TcpListener, TcpStream};

fn main() {
    let n: usize = env::args().nth(1).unwrap().parse().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut opened = Vec::with_capacity(n);
    let mut accepted = Vec::with_capacity(n);
    for _ in 0..n {
        opened.push(TcpStream::connect(("127.0.0.1", port)).unwrap());
        accepted.push(listener.accept().unwrap().0);
    }
    println!("{} {}", opened.len(), accepted.len());
}
