// different: blocking std::net, the echo side on its own thread, where
// main.ts runs both ends on one event loop
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn main() {
    let n: u64 = env::args().nth(1).unwrap().parse().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let echo = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.set_nodelay(true).unwrap();
        let mut b = [0u8; 64];
        loop {
            let got = s.read(&mut b).unwrap();
            if got == 0 {
                return;
            }
            s.write_all(&b[..got]).unwrap();
        }
    });
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.set_nodelay(true).unwrap();
    let mut sum: u64 = 0;
    let mut trips: u64 = 0;
    let mut next = b'x';
    let mut b = [0u8; 1];
    for left in (0..n).rev() {
        c.write_all(&[next]).unwrap();
        c.read_exact(&mut b).unwrap();
        sum += u64::from(b[0]) + (trips & 7);
        trips += 1;
        next = if left % 2 == 0 { b'x' } else { b'y' };
    }
    println!("{trips} {sum}");
    drop(c);
    echo.join().unwrap();
}
