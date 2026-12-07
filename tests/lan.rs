use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::Ordering::Relaxed;
use std::thread::sleep;
use std::time::{Duration, Instant};
use voicenest::room::{Captured, Role, Session};
use voicenest::SAMPLES;

fn until(mut ok: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(4);
    while !ok() {
        assert!(Instant::now() < until, "Se agotó el tiempo de espera");
        sleep(Duration::from_millis(5));
    }
}

fn receive(s: &Session, expected: i16) {
    until(|| s.audio.playback.pop().is_some_and(|v| v.pcm == [expected; SAMPLES]));
}

fn speak(s: &Session, value: i16) {
    s.audio.capture.send(Captured { at: Instant::now(), pcm: [value; SAMPLES] }).unwrap();
}

#[test]
fn three_endpoints_relay_pcm_without_echo_and_leave_cleanly() {
    let host = Session::open(Role::Host { room: "Prueba".into(), port: 0 }, "Ana").unwrap();
    let addr: SocketAddr = (Ipv4Addr::LOCALHOST, host.addr.port()).into();
    let b = Session::open(Role::Guest(addr), "Bea").unwrap();
    let c = Session::open(Role::Guest(addr), "Cris").unwrap();
    until(|| [&host,&b,&c].iter().all(|s| s.status.lock().unwrap().names.len() == 3));
    speak(&b, 1200);
    receive(&host, 1200); receive(&c, 1200);
    assert!(b.audio.playback.is_empty());
    speak(&host, -453);
    receive(&b, -453); receive(&c, -453);
    b.audio.meters.muted.store(true, Relaxed);
    speak(&b, 257);
    receive(&host, 0); receive(&c, 0);
    until(|| c.status.lock().unwrap().rtt_ms.is_some());
    drop(b);
    until(|| c.status.lock().unwrap().names.len() == 2);
    drop(host);
    until(|| c.status.lock().unwrap().error.is_some());
}
