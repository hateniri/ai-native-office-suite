use collab_proto::integration::{JmdSession, measure};
use office_core::snapshot::digest;
use serde_json::json;
use std::{env, io, path::Path};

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
        _ => {
            return Err(io::Error::other(
                "usage: yrs-integration measure | resume CHECKPOINT OUTPUT.jmd",
            ));
        }
    }
    Ok(())
}
