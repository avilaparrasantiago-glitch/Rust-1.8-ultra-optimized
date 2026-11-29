use criterion::{Criterion, criterion_group, criterion_main};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

fn status_ping(address: SocketAddr) -> io::Result<()> {
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
    socket.set_write_timeout(Some(Duration::from_secs(3)))?;
    // Handshake (protocol 47, localhost, status), status request and ping.
    let mut request = [
        15, 0, 47, 9, b'l', b'o', b'c', b'a', b'l', b'h', b'o', b's', b't', 0, 0, 1, 1, 0, 9, 1, 0,
        0, 0, 0, 0, 0, 0, 42,
    ];
    request[13..15].copy_from_slice(&address.port().to_be_bytes());
    socket.write_all(&request)?;
    let mut length = 0;
    for shift in [0, 7, 14] {
        let mut byte = [0];
        socket.read_exact(&mut byte)?;
        length |= usize::from(byte[0] & 127) << shift;
        if byte[0] < 128 {
            let consumed = io::copy(&mut (&mut socket).take(length as u64), &mut io::sink())?;
            if consumed == length as u64 {
                let mut pong = [0; 10];
                socket.read_exact(&mut pong)?;
                if pong == request[18..] {
                    return Ok(());
                }
            }
            break;
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid status or pong",
    ))
}

fn measure(c: &mut Criterion) {
    let Ok(address) = std::env::var("SYRUST_BENCH_ADDRESS") else {
        return;
    };
    let address = address
        .parse()
        .expect("SYRUST_BENCH_ADDRESS must be IP:port");
    c.bench_function("net/connect_status_ping", |b| {
        b.iter(|| status_ping(address).expect("status round trip failed"))
    });
}

criterion_group!(benches, measure);
criterion_main!(benches);
