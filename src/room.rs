use crate::mixer::Voice;
use crate::wire::{self, Message, MAX};
use crate::{Frame, PORT, SEATS};
use crossbeam_channel::{bounded, select, tick, Receiver, Sender};
use crossbeam_queue::ArrayQueue;
use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const HEARTBEAT: Duration = Duration::from_millis(750);
const TIMEOUT: Duration = Duration::from_secs(5);
const ANY: Ipv4Addr = Ipv4Addr::UNSPECIFIED;

#[derive(Clone, Default)]
pub struct Status {
    pub room: String,
    pub names: Vec<(u8, String)>,
    pub seat: Option<u8>,
    pub rtt_ms: Option<f32>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Meters {
    pub gaps: AtomicU64,
    pub drops: AtomicU64,
    pub muted: AtomicBool,
    pub capture_block_us: AtomicU32,
    pub playback_block_us: AtomicU32,
    activity: [AtomicU64; SEATS],
}

impl Meters {
    fn note_voice(&self, seat: u8, pcm: &Frame) {
        if pcm.iter().any(|s| s.unsigned_abs() > 800) {
            self.activity[seat as usize].fetch_add(1, Relaxed);
        }
    }

    pub fn activity(&self, seat: u8) -> u64 { self.activity[seat as usize].load(Relaxed) }
}

pub struct Captured {
    pub at: Instant,
    pub pcm: Frame,
}

#[derive(Clone)]
pub struct AudioPort {
    pub capture: Sender<Captured>,
    pub playback: Arc<ArrayQueue<Voice>>,
    pub meters: Arc<Meters>,
}

pub enum Role {
    Host { room: String, port: u16 },
    Guest(SocketAddr),
}

pub struct Session {
    pub audio: AudioPort,
    pub status: Arc<Mutex<Status>>,
    pub addr: SocketAddr,
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.stop.try_send(());
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}

fn invalid(text: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidInput, text) }

impl Session {
    pub fn open(role: Role, name: &str) -> io::Result<Self> {
        if wire::name(name.as_bytes()).is_none() { return Err(invalid("El nombre debe ocupar entre 1 y 40 bytes.")); }
        let bind_port = match &role {
            Role::Host { room, port } => {
                if wire::name(room.as_bytes()).is_none() { return Err(invalid("El nombre de la sala debe ocupar entre 1 y 40 bytes.")); }
                *port
            }
            Role::Guest(_) => 0,
        };
        let sock = UdpSocket::bind((ANY, bind_port))?;
        sock.set_read_timeout(Some(Duration::from_millis(100)))?;
        let addr = sock.local_addr()?;
        let (capture, frames) = bounded(3);
        let (stop, quit) = bounded(1);
        let status = Arc::new(Mutex::new(Status::default()));
        let audio = AudioPort { capture, playback: Arc::new(ArrayQueue::new(64)), meters: Arc::new(Meters::default()) };
        let link = Link { sock, status: status.clone(), playback: audio.playback.clone(), meters: audio.meters.clone() };
        let user = name.to_owned();
        let worker = thread::Builder::new().name("voicenest-room".into()).spawn(move || {
            if let Err(e) = run(&link, role, user, frames, quit) { link.status.lock().unwrap().error = Some(e.to_string()); }
        })?;
        Ok(Self { audio, status, addr, stop, worker: Some(worker) })
    }
}

struct Datagram { src: SocketAddr, len: usize, data: [u8; MAX + 1] }
struct Link {
    sock: UdpSocket,
    status: Arc<Mutex<Status>>,
    playback: Arc<ArrayQueue<Voice>>,
    meters: Arc<Meters>,
}

fn send(sock: &UdpSocket, dest: SocketAddr, kind: u8, key: u64, seat: u8, sequence: u32, body: &[u8]) {
    let mut buf = [0; MAX];
    let len = wire::encode(&mut buf, Message { kind, key, seat, sequence, body });
    let _ = sock.send_to(&buf[..len], dest);
}

impl Link {
    fn play(&self, m: Message<'_>, seat: u8) {
        let voice = Voice { seat, sequence: m.sequence, pcm: wire::read_pcm(m.body) };
        self.meters.note_voice(seat, &voice.pcm);
        if self.playback.force_push(voice).is_some() { self.meters.drops.fetch_add(1, Relaxed); }
    }
}

struct Peer { addr: SocketAddr, seat: u8, name: String, nonce: u64, key: u64, seen: Instant }
struct Host { room: String, name: String, peers: Vec<Peer> }

impl Host {
    fn roster(&self, link: &Link) {
        let mut names = vec![(0, self.name.clone())];
        names.extend(self.peers.iter().map(|p| (p.seat, p.name.clone())));
        names.sort_by_key(|v| v.0);
        let mut body = Vec::with_capacity(SEATS * 42);
        for (seat, name) in &names {
            body.extend_from_slice(&[*seat, name.len() as u8]);
            body.extend_from_slice(name.as_bytes());
        }
        for p in &self.peers { send(&link.sock, p.addr, wire::ROSTER, p.key, 0, 0, &body); }
        let mut s = link.status.lock().unwrap();
        s.names = names;
        s.room.clone_from(&self.room);
        s.seat = Some(0);
    }

    fn voice(&self, link: &Link, seat: u8, seq: u32, body: &[u8]) {
        for p in &self.peers {
            if p.seat != seat { send(&link.sock, p.addr, wire::VOICE, p.key, seat, seq, body); }
        }
    }

    fn packet(&mut self, link: &Link, src: SocketAddr, m: Message<'_>) {
        if m.kind == wire::DISCOVER {
            send(&link.sock, src, wire::OFFER, m.key, 0, 0, self.room.as_bytes());
            return;
        }
        if m.kind == wire::JOIN {
            let index = self.peers.iter().position(|p| p.addr == src);
            let idx = match index {
                Some(idx) if self.peers[idx].nonce == m.key => idx,
                Some(_) => return,
                None => {
                    let Some(seat) = (1..SEATS as u8).find(|s| self.peers.iter().all(|p| p.seat != *s)) else {
                        send(&link.sock, src, wire::FULL, m.key, 0, 0, &[]); return;
                    };
                    self.peers.push(Peer { addr: src, seat, name: wire::name(m.body).unwrap().into(),
                        nonce: m.key, key: rand::random(), seen: Instant::now() });
                    self.peers.len() - 1
                }
            };
            let p = &self.peers[idx];
            let mut body = p.key.to_le_bytes().to_vec();
            body.extend_from_slice(self.room.as_bytes());
            send(&link.sock, src, wire::WELCOME, m.key, p.seat, 0, &body);
            self.roster(link);
            return;
        }
        let Some(idx) = self.peers.iter().position(|p| p.addr == src && p.key == m.key) else { return };
        let seat = self.peers[idx].seat;
        match m.kind {
            wire::VOICE => {
                self.peers[idx].seen = Instant::now();
                link.play(m, seat);
                self.voice(link, seat, m.sequence, m.body);
            }
            wire::PING => {
                self.peers[idx].seen = Instant::now();
                send(&link.sock, src, wire::PONG, m.key, seat, m.sequence, &[]);
            }
            wire::LEAVE => { self.peers.swap_remove(idx); self.roster(link); }
            _ => {}
        }
    }
}

struct Guest {
    host: SocketAddr, name: String, nonce: u64, session: Option<(u64, u8)>,
    ping: u32, sent: Instant, seen: Instant,
}

impl Guest {
    fn heartbeat(&mut self, link: &Link) {
        if let Some((key, seat)) = self.session {
            self.ping = self.ping.wrapping_add(1);
            self.sent = Instant::now();
            send(&link.sock, self.host, wire::PING, key, seat, self.ping, &[]);
        } else {
            send(&link.sock, self.host, wire::JOIN, self.nonce, 0, 0, self.name.as_bytes());
        }
    }

    fn packet(&mut self, link: &Link, src: SocketAddr, m: Message<'_>) -> io::Result<()> {
        if src != self.host { return Ok(()); }
        if self.session.is_none() && m.key == self.nonce {
            if m.kind == wire::FULL { return Err(invalid("La sala está llena.")); }
            if m.kind == wire::WELCOME && m.seat != 0 {
                self.session = Some((u64::from_le_bytes(m.body[..8].try_into().unwrap()), m.seat));
                self.seen = Instant::now();
                let mut status = link.status.lock().unwrap();
                status.seat = Some(m.seat);
                status.room = wire::name(&m.body[8..]).unwrap().to_owned();
            }
            return Ok(());
        }
        let Some((key, own)) = self.session else { return Ok(()) };
        if key != m.key { return Ok(()); }
        match m.kind {
            wire::VOICE if m.seat != own => link.play(m, m.seat),
            wire::PONG if m.sequence == self.ping => {
                link.status.lock().unwrap().rtt_ms = Some(self.sent.elapsed().as_secs_f32() * 1000.0);
            }
            wire::ROSTER => link.status.lock().unwrap().names = wire::parse_roster(m.body).unwrap(),
            wire::CLOSED => return Err(invalid("El anfitrión cerró la sala.")),
            _ => return Ok(()),
        }
        self.seen = Instant::now();
        Ok(())
    }
}

fn run(link: &Link, role: Role, name: String, frames: Receiver<Captured>, quit: Receiver<()>) -> io::Result<()> {
    let rx_sock = link.sock.try_clone()?;
    let (incoming_tx, incoming) = bounded::<Datagram>(64);
    let running = Arc::new(AtomicBool::new(true));
    let reader_active = running.clone();
    let reader = thread::Builder::new().name("voicenest-udp".into()).spawn(move || -> io::Result<()> {
        while reader_active.load(Relaxed) {
            let mut data = [0; MAX + 1];
            match rx_sock.recv_from(&mut data) {
                Ok((len, src)) if len <= MAX => { let _ = incoming_tx.try_send(Datagram { data, len, src }); }
                Ok(_) => {}
                Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::ConnectionReset | io::ErrorKind::Interrupted) || e.raw_os_error() == Some(10040) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })?;
    let (mut host, mut guest) = match role {
        Role::Host { room, .. } => {
            let host = Host { room, name, peers: Vec::new() }; host.roster(link); (Some(host), None)
        }
        Role::Guest(addr) => {
            let now = Instant::now();
            let mut guest = Guest { host: addr, name, nonce: rand::random(), session: None,
                ping: 0, sent: now, seen: now };
            guest.heartbeat(link); (None, Some(guest))
        }
    };
    let timer = tick(HEARTBEAT);
    let mut seq = 0_u32;
    let result = loop {
        select! {
            recv(quit) -> _ => break Ok(()),
            recv(incoming) -> packet => {
                let Ok(d) = packet else { break Err(invalid("Recepción UDP interrumpida.")); };
                if let Some(m) = wire::decode(&d.data[..d.len]) {
                    if let Some(h) = &mut host { h.packet(link, d.src, m); }
                    if let Some(g) = &mut guest {
                        if let Err(err) = g.packet(link, d.src, m) { break Err(err); }
                    }
                }
            }
            recv(frames) -> captured => {
                let Ok(frame) = captured else { break Ok(()); };
                if frame.at.elapsed() > Duration::from_millis(25) { link.meters.drops.fetch_add(1, Relaxed); continue; }
                let muted = link.meters.muted.load(Relaxed);
                let body = if muted { [0; crate::SAMPLES * 2] } else { wire::pcm_bytes(&frame.pcm) };
                if !muted {
                    if let Some(seat) = host.as_ref().map(|_| 0).or_else(|| guest.as_ref()?.session.map(|x| x.1)) {
                        link.meters.note_voice(seat, &frame.pcm);
                    }
                }
                if let Some(h) = &host { h.voice(link, 0, seq, &body); }
                if let Some(g) = &guest {
                    if let Some((key, seat)) = g.session { send(&link.sock, g.host, wire::VOICE, key, seat, seq, &body); }
                }
                seq = seq.wrapping_add(1);
            }
            recv(timer) -> _ => {
                if let Some(h) = &mut host {
                    h.peers.retain(|p| p.seen.elapsed() < TIMEOUT);
                    h.roster(link);
                }
                if let Some(g) = &mut guest {
                    if g.seen.elapsed() >= TIMEOUT { break Err(invalid("El anfitrión no responde. Comprueba la IP y la red privada.")); }
                    g.heartbeat(link);
                }
            }
        }
    };
    if let Some(h) = host {
        for p in h.peers { send(&link.sock, p.addr, wire::CLOSED, p.key, 0, 0, &[]); }
    }
    if let Some(g) = guest {
        if let Some((key, seat)) = g.session { send(&link.sock, g.host, wire::LEAVE, key, seat, 0, &[]); }
    }
    running.store(false, Relaxed);
    reader.join().map_err(|_| invalid("Falló el lector UDP."))??;
    result
}

/// Search runs only on demand and uses an ephemeral source port, including on the host PC.
pub fn discover() -> io::Result<Vec<(SocketAddr, String)>> {
    let sock = UdpSocket::bind((ANY, 0))?;
    sock.set_broadcast(true)?;
    sock.set_read_timeout(Some(Duration::from_millis(140)))?;
    let key = rand::random();
    let mut rooms = BTreeMap::new();
    let until = Instant::now() + Duration::from_millis(950);
    let mut next = Instant::now();
    let mut buf = [0; MAX + 1];
    while Instant::now() < until {
        if Instant::now() >= next {
            send(&sock, (Ipv4Addr::BROADCAST, PORT).into(), wire::DISCOVER, key, 0, 0, &[]);
            next += Duration::from_millis(300);
        }
        match sock.recv_from(&mut buf) {
            Ok((n, addr)) => {
                if let Some(m) = wire::decode(&buf[..n]) {
                    if m.kind == wire::OFFER && m.key == key && addr.port() == PORT {
                        rooms.insert(addr, wire::name(m.body).unwrap().to_owned());
                    }
                }
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::ConnectionReset) || e.raw_os_error() == Some(10040) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(rooms.into_iter().collect())
}
