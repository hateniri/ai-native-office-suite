use collab_proto::integration::{
    JmdSession, measure,
    room::{
        Device, Room,
        delivery::{Route, Transfer},
        lock_checkpoint,
    },
};
use office_core::snapshot::digest;
use serde_json::json;
use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::Path,
};

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "measure" => {
            println!(
                "{}",
                json!({"offline": measure::offline()?, "scale": measure::scale(50)?})
            );
        }
        [cmd, checkpoint, output] if cmd == "resume" => {
            let session = JmdSession::resume(Path::new(checkpoint))?;
            session.save_jmd(Path::new(output))?;
            let notices: Vec<_> = session
                .notifications()
                .into_iter()
                .filter(|n| n.recipient == session.actor())
                .collect();
            println!(
                "{}",
                json!({"actor": session.actor(), "notices": notices,
                "sha256": digest(&std::fs::read(output)?)})
            );
        }
        [cmd, roster, checkpoint, principal, installation] if cmd == "inbox" => {
            let device = Device {
                principal: principal.parse().map_err(io::Error::other)?,
                installation: installation.parse().map_err(io::Error::other)?,
            };
            let room = Room::restore(Path::new(roster))?;
            let mut peer = room.resume(device, Path::new(checkpoint))?;
            peer.dispatch();
            println!(
                "{}",
                json!({"writer":peer.writer(),"inbox":peer.inbox(),
                "sha256":digest(&peer.snapshot()?)})
            );
        }
        [cmd, archive] if cmd == "previous" => {
            let path = Path::new(archive);
            let epoch = Room::previous_epoch(path)?
                .ok_or_else(|| io::Error::other("no retained generation"))?;
            let recovered = Room::recover_previous(path, epoch)?;
            io::stdout().lock().write_all(&recovered.canonical)?;
        }
        [cmd, roster, checkpoint, settings, transport] if cmd == "pull-once" => {
            let route: Route = serde_json::from_slice(&fs::read(settings)?)?;
            let path = Path::new(checkpoint);
            let _lock = lock_checkpoint(path)?;
            let mut peer = Room::restore(Path::new(roster))?.resume(route.target_device(), path)?;
            let mut input = io::stdin().lock();
            let mut out = io::stdout().lock();
            let transfer = if transport == "stdio" {
                let request = route.request(&peer)?;
                out.write_all(&request)?;
                out.flush()?;
                let (received, notices) = route.deliver(&mut peer, &mut input)?;
                Transfer {
                    sent: request.len(),
                    received,
                    notices,
                }
            } else {
                let port = transport.parse().map_err(io::Error::other)?;
                route.pull(&mut peer, port)?
            };
            serde_json::to_writer(
                &mut out,
                &json!({"transfer":transfer,"inbox":peer.inbox(),"sha256":digest(&peer.snapshot()?)}),
            )?;
            out.write_all(b"\n")?;
            out.flush()?; // Presentation is observable before the disk acknowledgement.
            let mut ack = String::new();
            input.read_line(&mut ack)?;
            if ack.trim_end() != "checkpoint" {
                return Err(io::Error::other(
                    "delivery was presented but not checkpointed",
                ));
            }
            peer.checkpoint(path)?;
        }
        _ => {
            return Err(io::Error::other(
                "usage: yrs-integration measure | resume CHECKPOINT OUTPUT.jmd | inbox ROSTER CHECKPOINT PRINCIPAL INSTALLATION | previous ARCHIVE | pull-once ROSTER CHECKPOINT ROUTE TCP_PORT|stdio",
            ));
        }
    }
    Ok(())
}
