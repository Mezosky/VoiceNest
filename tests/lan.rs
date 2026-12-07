use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};
use voicenest::room::{Captured, ChatLine, Role, Session};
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

fn read(s: &Session, seat: u8, name: &str, text: &str) -> u64 {
    let line = s.chat.recv_timeout(Duration::from_secs(4)).expect("No llegó el mensaje de chat");
    assert_eq!((line.seat, line.name.as_str(), line.text.as_str()), (seat, name, text));
    line.at
}

#[test]
fn chat_reaches_everyone_in_order_and_late_guests_get_the_history() {
    let old = ChatLine { at: 10, seat: 3, name: "Dani".into(), text: "ayer".into() };
    let notices = Arc::new(AtomicUsize::new(0));
    let count = notices.clone();
    let host = Session::open_with_history(Role::Host { room: "Chat".into(), port: 0 }, "Ana", vec![old],
        Some(Box::new(move |line| { assert_eq!(line.name, "Bea"); count.fetch_add(1, Relaxed); }))).unwrap();
    let addr: SocketAddr = (Ipv4Addr::LOCALHOST, host.addr.port()).into();
    let b = Session::open(Role::Guest(addr), "Bea").unwrap();
    until(|| b.status.lock().unwrap().seat.is_some());
    assert_eq!(read(&b, 3, "Dani", "ayer"), 10);
    assert!(!b.say("   ") && !b.say(&"x".repeat(401)));
    assert!(b.say("  hola  ") && b.say("¿se oye?") && host.say("alto y claro"));
    let mut seen = Vec::new();
    for _ in 0..3 {
        let line = host.chat.recv_timeout(Duration::from_secs(4)).unwrap();
        assert!(seen.last().is_none_or(|(at, _)| *at < line.at));
        seen.push((line.at, line.text));
    }
    // El orden entre personas lo fija el anfitrión; cada persona conserva el suyo.
    let texts: Vec<&str> = seen.iter().map(|(_, text)| text.as_str()).collect();
    let place = |text: &str| texts.iter().position(|t| *t == text).unwrap();
    assert!(place("hola") < place("¿se oye?") && texts.contains(&"alto y claro"));
    for (_, text) in &seen {
        let line = b.chat.recv_timeout(Duration::from_secs(4)).unwrap();
        assert_eq!(&line.text, text);
    }
    let c = Session::open(Role::Guest(addr), "Cris").unwrap();
    read(&c, 3, "Dani", "ayer");
    for (at, text) in &seen {
        let line = c.chat.recv_timeout(Duration::from_secs(4)).unwrap();
        assert_eq!((line.at, &line.text), (*at, text));
    }
    assert!(host.chat.is_empty() && b.chat.is_empty() && c.chat.is_empty());
    // Dos mensajes de Bea avisan a la anfitriona; el suyo propio y el historial no.
    assert_eq!(notices.load(Relaxed), 2);
}
