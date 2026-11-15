// different: blocking std::net with a thread per connection on each end,
// where main.ts drives every connection on one event loop
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn main() {
    let args: Vec<String> = env::args().collect();
    let c: u64 = args[1].parse().unwrap();
    let rounds: u64 = args[2].parse().unwrap();
    let size: usize = args[3].parse().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let mut echoes = Vec::new();
        for _ in 0..c {
            let (mut s, _) = listener.accept().unwrap();
            echoes.push(thread::spawn(move || {
                s.set_nodelay(true).unwrap();
                let mut b = [0u8; 16 * 1024];
                loop {
                    let got = s.read(&mut b).unwrap();
                    if got == 0 {
                        return;
                    }
                    s.write_all(&b[..got]).unwrap();
                }
            }));
        }
        for e in echoes {
            e.join().unwrap();
        }
    });
    let clients: Vec<_> = (0..c)
        .map(|k| {
            thread::spawn(move || {
                let msg: Vec<u8> = (0..size)
                    .map(|i| b'a' + ((i as u64 + k) % 26) as u8)
                    .collect();
                let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
                s.set_nodelay(true).unwrap();
                let mut back = vec![0u8; size];
                let (mut echoed, mut sum) = (0u64, 0u64);
                for _ in 0..rounds {
                    s.write_all(&msg).unwrap();
                    s.read_exact(&mut back).unwrap();
                    for &b in &back {
                        sum = (sum + u64::from(b) * (k + 1)) % 1_000_000_007;
                    }
                    echoed += size as u64;
                }
                (echoed, sum)
            })
        })
        .collect();
    let (mut echoed, mut sum) = (0u64, 0u64);
    for t in clients {
        let (e, s) = t.join().unwrap();
        echoed += e;
        sum = (sum + s) % 1_000_000_007;
    }
    server.join().unwrap();
    println!("{} {} {}", c * rounds, echoed, sum);
}
