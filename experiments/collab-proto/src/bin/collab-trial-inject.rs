//! Private JSON-lines endpoint for one enrolled external writer.
use collab_proto::integration::room::{
    Room,
    injection::{Access, InjectionSession},
};
use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::Path,
};

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [roster, checkpoint, policy] = args.as_slice() else {
        return Err(io::Error::other(
            "usage: collab-trial-inject ROSTER CHECKPOINT ACCESS.json",
        ));
    };
    let token = env::var("COLLAB_TRIAL_TOKEN").unwrap_or_default();
    let access: Access = serde_json::from_slice(&fs::read(policy)?)?;
    let path = Path::new(checkpoint);
    let mut session = InjectionSession::open(&Room::restore(Path::new(roster))?, path, access)?;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response = session.call(&token, line?.as_bytes());
        serde_json::to_writer(&mut out, &response)?;
        out.write_all(b"\n")?;
        out.flush()?;
    }
    Ok(())
}
