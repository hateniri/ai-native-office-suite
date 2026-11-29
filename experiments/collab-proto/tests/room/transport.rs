use super::*;
use collab_proto::integration::room::delivery::{self, FRAME_OVERHEAD, Listener, Route};
use office_core::Sheet;
use std::{
    collections::BTreeMap,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Shutdown, TcpStream},
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Native,
    Framed,
    Tcp,
}

struct Network {
    mode: Mode,
    routes: BTreeMap<(usize, usize), Route>,
    listeners: Vec<Listener>,
}

impl Network {
    fn new(p: &[Peer], mode: Mode) -> io::Result<Self> {
        let mut network = Self {
            mode,
            routes: BTreeMap::new(),
            listeners: Vec::new(),
        };
        for (from, source) in p.iter().enumerate() {
            if mode == Mode::Tcp {
                network.listeners.push(Listener::bind()?);
            }
            if mode != Mode::Native {
                for (to, target) in p.iter().enumerate() {
                    if from != to {
                        network
                            .routes
                            .insert((from, to), Route::issue(source, target)?);
                    }
                }
            }
        }
        Ok(network)
    }

    fn sockets(&self, from: usize) -> io::Result<Option<(TcpStream, TcpStream)>> {
        let Some(listener) = self.listeners.get(from) else {
            return Ok(None);
        };
        let client = delivery::connect(listener.port()?)?;
        Ok(Some((client, listener.accept()?)))
    }
}

// Each pending response has its own connection. Holding an older response here
// allows a newer one to arrive first without reordering bytes inside a stream.
struct Pending<'a> {
    route: Option<&'a Route>,
    sockets: Option<(TcpStream, TcpStream)>,
    response: Vec<u8>,
    request_len: usize,
}

impl<'a> Pending<'a> {
    fn start(p: &[Peer], from: usize, to: usize, network: &'a Network) -> io::Result<Self> {
        if network.mode == Mode::Native {
            return Ok(Self {
                route: None,
                sockets: None,
                response: packet(p, from, to),
                request_len: p[to].cursor()?.len(),
            });
        }
        let route = &network.routes[&(from, to)];
        let request = route.request(&p[to])?;
        let mut sockets = network.sockets(from)?;
        let response = if let Some((client, server)) = &mut sockets {
            client.write_all(&request)?;
            route.response(&p[from], server)?
        } else {
            route.response(&p[from], &mut request.as_slice())?
        };
        Ok(Self {
            route: Some(route),
            sockets,
            response,
            request_len: request.len(),
        })
    }

    fn finish(self, target: &mut Peer) -> io::Result<Vec<Notice>> {
        let Some(route) = self.route else {
            return target.receive(&self.response);
        };
        let (size, notices) = if let Some((mut client, mut server)) = self.sockets {
            server.write_all(&self.response)?;
            route.deliver(target, &mut client)?
        } else {
            route.deliver(target, &mut self.response.as_slice())?
        };
        assert_eq!(size, self.response.len());
        Ok(notices)
    }

    fn cut(mut self, target: &mut Peer, receiver_stops: bool) -> usize {
        let prefix = &self.response[..self.response.len() / 2];
        let route = self.route.take().unwrap();
        if let Some((mut client, mut server)) = self.sockets {
            server.write_all(prefix).unwrap();
            if receiver_stops {
                let mut part = vec![0; prefix.len()];
                client.read_exact(&mut part).unwrap();
                assert_eq!(part, prefix);
                client.shutdown(Shutdown::Both).unwrap();
            } else {
                server.shutdown(Shutdown::Both).unwrap();
                assert_eq!(
                    route.deliver(target, &mut client).unwrap_err().kind(),
                    io::ErrorKind::UnexpectedEof
                );
            }
        } else if !receiver_stops {
            assert_eq!(
                route.deliver(target, &mut &prefix[..]).unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        }
        self.request_len + prefix.len()
    }
}

fn cut_request(p: &[Peer], from: usize, to: usize, network: &Network) -> usize {
    let route = &network.routes[&(from, to)];
    let req = route.request(&p[to]).unwrap();
    let prefix = &req[..req.len() / 2];
    let err = if let Some((mut client, mut server)) = network.sockets(from).unwrap() {
        client.write_all(prefix).unwrap();
        client.shutdown(Shutdown::Both).unwrap();
        route.response(&p[from], &mut server).unwrap_err()
    } else {
        route.response(&p[from], &mut &prefix[..]).unwrap_err()
    };
    assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    prefix.len()
}

fn pull(p: &mut [Peer], from: usize, to: usize, network: &Network) -> Vec<Notice> {
    Pending::start(p, from, to, network)
        .unwrap()
        .finish(&mut p[to])
        .unwrap()
}

fn exercise(mode: Mode, sheet: bool) -> (Vec<u8>, Vec<Vec<Notice>>) {
    let devices = [device(1, 1), device(2, 2), device(1, 3), device(4, 4)];
    let (mut p, one, two, qty) = if sheet {
        let Document::Sheet(b) = load(INVOICE).unwrap() else {
            unreachable!()
        };
        let Sheet::Table(t) = &b.sheets[0] else {
            unreachable!()
        };
        (
            Room::jsheet(INVOICE, t.id, &devices).unwrap().1,
            t.rows[0].id,
            t.rows[1].id,
            Some(t.columns[1].id),
        )
    } else {
        (
            Room::jmd(SEED, &devices).unwrap().1,
            seed_blocks()[1].id,
            seed_blocks()[0].id,
            None,
        )
    };
    let network = Network::new(&p, mode).unwrap();
    let delete = |p: &mut Peer, id| {
        if sheet {
            p.edit_sheet(SheetEdit::DeleteRow(id))
        } else {
            p.edit_jmd(&Op::Delete { id })
        }
    };
    delete(&mut p[0], one).unwrap();
    delete(&mut p[0], two).unwrap();
    delete(&mut p[3], one).unwrap();
    for (i, id, text) in [(17, one, "復"), (29, two, "帰")] {
        if let Some(column) = qty {
            p[1].edit_sheet(SheetEdit::Cell {
                row: id,
                column,
                value: json!(i),
            })
            .unwrap();
        } else {
            p[1].edit_jmd(&splice(id, 0, 0, text)).unwrap();
        }
    }
    pull(&mut p, 0, 1, &network);
    pull(&mut p, 3, 1, &network);
    delete(&mut p[1], one).unwrap();
    if let Some(column) = qty {
        p[1].edit_sheet(SheetEdit::Cell {
            row: two,
            column,
            value: json!(31),
        })
        .unwrap();
    } else {
        p[1].edit_jmd(&attr(two, "担当", "遠隔")).unwrap();
    }
    let late = Pending::start(&p, 1, 0, &network).unwrap();
    let duplicate = Pending::start(&p, 1, 0, &network).unwrap();
    let received = pull(&mut p, 1, 2, &network);
    assert_eq!(received.len(), 2);
    p[2].mark_read(received[0].id).unwrap();
    assert_eq!(pull(&mut p, 1, 3, &network).len(), 1);
    let before = p[0].cursor().unwrap();
    let mut interrupted = [0; 3];
    if mode != Mode::Native {
        interrupted[0] = cut_request(&p, 2, 0, &network);
        interrupted[1] = Pending::start(&p, 2, 0, &network)
            .unwrap()
            .cut(&mut p[0], false);
        interrupted[2] = Pending::start(&p, 2, 0, &network)
            .unwrap()
            .cut(&mut p[0], true);
        assert_eq!(before, p[0].cursor().unwrap());
        assert!(p[0].inbox().is_empty());
    }
    let start = Instant::now();
    if mode != Mode::Native {
        thread::sleep(Duration::from_millis(12));
    }
    let retry = Pending::start(&p, 2, 0, &network).unwrap();
    let (sent, received) = (retry.request_len, retry.response.len());
    let new = retry.finish(&mut p[0]).unwrap();
    let duration = start.elapsed();
    assert_eq!(
        new.iter().map(|n| n.read).collect::<Vec<_>>(),
        [true, false]
    );
    assert!(late.finish(&mut p[0]).unwrap().is_empty());
    assert!(duplicate.finish(&mut p[0]).unwrap().is_empty());
    for from in 0..p.len() {
        for to in 0..p.len() {
            if from != to {
                pull(&mut p, from, to, &network);
            }
        }
    }
    let bytes = canonical(&p);
    let inboxes: Vec<_> = p.iter().map(Peer::inbox).collect();
    assert_eq!(
        inboxes.iter().map(Vec::len).collect::<Vec<_>>(),
        [2, 0, 2, 1]
    );
    assert_eq!(
        inboxes
            .iter()
            .map(|v| v.iter().filter(|n| n.read).count())
            .collect::<Vec<_>>(),
        [1, 0, 1, 0]
    );
    if !sheet {
        assert_eq!(
            digest(&bytes),
            "d8c9e5a85ebb5786206bb9d7b5b2222bc051c26f23c10984c7d2e6c93293554e"
        );
    }
    println!(
        "reconnect mode={mode:?} sheet={sheet} interrupted={interrupted:?} sent={sent} received={received} reconnect_us={} bytes={} sha={}",
        duration.as_micros(),
        bytes.len(),
        digest(&bytes)
    );
    (bytes, inboxes)
}

#[test]
fn framed_reconnects_match_the_native_offline_merge_for_both_formats() {
    for sheet in [false, true] {
        assert_eq!(exercise(Mode::Framed, sheet), exercise(Mode::Native, sheet));
    }
}
#[test]
fn tcp_loopback_jmd_delay_reordering_duplicates_and_partial_disconnects() {
    assert_eq!(exercise(Mode::Tcp, false), exercise(Mode::Native, false));
}
#[test]
fn tcp_loopback_jsheet_delay_reordering_duplicates_and_partial_disconnects() {
    assert_eq!(exercise(Mode::Tcp, true), exercise(Mode::Native, true));
}

#[test]
fn route_credentials_wrong_endpoints_and_incomplete_frames_fail_before_delivery() {
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let route = Route::issue(&p[0], &p[1]).unwrap();
    p[0].edit_jmd(&splice(seed_blocks()[0].id, 0, 0, "改"))
        .unwrap();
    let request = route.request(&p[1]).unwrap();
    let response = route.response(&p[0], &mut request.as_slice()).unwrap();
    let other = Route::issue(&p[0], &p[1]).unwrap();
    assert!(other.response(&p[0], &mut request.as_slice()).is_err());
    assert!(route.request(&p[2]).is_err());
    assert!(route.response(&p[2], &mut request.as_slice()).is_err());
    let before = p[1].cursor().unwrap();
    assert!(other.deliver(&mut p[1], &mut response.as_slice()).is_err());
    for cut in [
        0,
        3,
        4,
        FRAME_OVERHEAD - 1,
        FRAME_OVERHEAD,
        response.len() - 1,
    ] {
        assert!(route.deliver(&mut p[1], &mut &response[..cut]).is_err());
    }
    assert!(
        route
            .deliver(&mut p[1], &mut &u32::MAX.to_be_bytes()[..])
            .is_err()
    );
    assert_eq!(p[1].cursor().unwrap(), before);
    route.deliver(&mut p[1], &mut response.as_slice()).unwrap();
    settle(&mut p);
    let tmp = tempfile::tempdir().unwrap();
    room.compact(&mut p, &tmp.path().join("generations"))
        .unwrap();
    assert!(route.request(&p[1]).is_err());
}

fn crash_delivery(tcp: bool) {
    let (room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let id = seed_blocks()[0].id;
    p[0].edit_jmd(&Op::Delete { id }).unwrap();
    p[1].edit_jmd(&splice(id, 0, 0, "再提示")).unwrap();
    send(&mut p, 0, 1);
    let dir = tempfile::tempdir().unwrap();
    let (roster, disk, config) = (
        dir.path().join("room"),
        dir.path().join("device"),
        dir.path().join("route"),
    );
    room.checkpoint(&roster).unwrap();
    p[0].checkpoint(&disk).unwrap();
    let original = fs::read(&disk).unwrap();
    let route = Route::issue(&p[1], &p[0]).unwrap();
    fs::write(&config, serde_json::to_vec(&route).unwrap()).unwrap();
    let mut presentations = Vec::new();
    let mut keys = Vec::new();
    for attempt in 0..3 {
        let listener = tcp.then(|| Listener::bind().unwrap());
        let transport = listener
            .as_ref()
            .map(|s| s.port().unwrap().to_string())
            .unwrap_or_else(|| "stdio".into());
        let mut child = Command::new(env!("CARGO_BIN_EXE_yrs-integration"))
            .arg("pull-once")
            .arg(&roster)
            .arg(&disk)
            .arg(&config)
            .arg(transport)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        if let Some(listener) = listener {
            route.serve_once(&p[1], &listener).unwrap();
        } else {
            let reply = route.response(&p[1], &mut out).unwrap();
            input.write_all(&reply).unwrap();
            input.flush().unwrap();
        }
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        let report: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(report["sha256"], digest(&p[1].snapshot().unwrap()));
        assert_eq!(report["inbox"].as_array().unwrap().len(), 1);
        presentations.push(report["transfer"]["notices"].as_array().unwrap().len());
        keys.push(report["inbox"][0].clone());
        if attempt == 0 {
            child.kill().unwrap();
            assert!(!child.wait().unwrap().success());
            assert_eq!(fs::read(&disk).unwrap(), original);
        } else {
            input.write_all(b"checkpoint\n").unwrap();
            assert!(child.wait().unwrap().success());
        }
    }
    assert_eq!(presentations, [1, 1, 0]);
    assert!(keys.iter().all(|id| id == &keys[0]));
    assert_eq!(
        room.resume(p[0].writer().device, &disk)
            .unwrap()
            .inbox()
            .len(),
        1
    );
    println!(
        "crash delivery tcp={tcp} presentations={presentations:?} key={}",
        keys[0]["id"]
    );
}

#[test]
fn stdio_crash_after_presentation_replays_only_until_durable_checkpoint() {
    crash_delivery(false);
}
#[test]
fn tcp_loopback_crash_after_presentation_replays_only_until_durable_checkpoint() {
    crash_delivery(true);
}
