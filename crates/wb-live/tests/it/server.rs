//! A loopback server of the test's own (wb-cli's live tests use it too).

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Server {
    pub port: u16,
    /// The bytes of each connection's request.
    seen: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Server {
    /// Reads each connection's request whole, then lets `reply` answer it.
    pub fn new(reply: impl Fn(&mut TcpStream) + Send + Sync + 'static) -> Server {
        Server::reading(move |s, _| reply(s))
    }

    /// [`Server::new`] whose `reply` is given the request as text.
    pub fn reading(reply: impl Fn(&mut TcpStream, &str) + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("address").port();
        let seen: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
        let kept = seen.clone();
        let reply = Arc::new(reply);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let slot = {
                    let mut seen = kept.lock().expect("seen");
                    seen.push(Vec::new());
                    seen.len() - 1
                };
                let (kept, reply) = (kept.clone(), reply.clone());
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    read_request(&mut stream, |bytes| kept.lock().expect("seen")[slot] = bytes.to_vec());
                    let request = String::from_utf8_lossy(&kept.lock().expect("seen")[slot]).into_owned();
                    reply(&mut stream, &request);
                });
            }
        });
        Server { port, seen }
    }

    pub fn answering(response: &'static [u8]) -> Server {
        Server::new(move |s| {
            let _ = s.write_all(response);
        })
    }

    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn connections(&self) -> usize {
        self.seen.lock().expect("seen").len()
    }

    /// Every connection's request.
    pub fn all(&self) -> Vec<String> {
        let seen = self.seen.lock().expect("seen");
        seen.iter().map(|b| String::from_utf8_lossy(b).into_owned()).collect()
    }

    /// The one request sent.
    pub fn request(&self) -> String {
        let seen = self.seen.lock().expect("seen");
        assert_eq!(seen.len(), 1, "one connection");
        String::from_utf8_lossy(&seen[0]).into_owned()
    }

    pub fn request_bytes(&self) -> Vec<u8> {
        self.seen.lock().expect("seen")[0].clone()
    }
}

/// The head, then as many bytes as `Content-Length` says.
fn read_request(stream: &mut TcpStream, mut keep: impl FnMut(&[u8])) {
    let mut bytes = Vec::new();
    let mut block = [0; 65536];
    loop {
        let Ok(n @ 1..) = stream.read(&mut block) else { return };
        bytes.extend_from_slice(&block[..n]);
        keep(&bytes);
        let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
        let length = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .and_then(|v| v.trim().parse::<usize>().ok());
        if bytes.len() >= end + 4 + length.unwrap_or(0) {
            return;
        }
    }
}
