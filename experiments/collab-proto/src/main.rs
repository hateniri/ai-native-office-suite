use collab_proto::{AutomergeStore, YrsStore, workload};
use office_core::snapshot::digest;
use serde_json::json;
use std::env;

fn main() {
    let mut args = env::args().skip(1);
    let seed: u64 = args
        .next()
        .map_or(20261129, |v| v.parse().expect("numeric seed"));
    let operations: usize = args
        .next()
        .map_or(1000, |v| v.parse().expect("operation count"));
    let rounds: usize = args.next().map_or(5, |v| v.parse().expect("repetitions"));
    assert!(
        args.next().is_none() && rounds > 0 && operations > 0,
        "collab-proto [seed operations rounds]"
    );
    let trace = workload::trace(seed, operations);
    let order = workload::mix_order(trace.len(), seed ^ 0x0527);
    println!(
        "{}",
        json!({"seed":seed,"operations":operations,"rounds":rounds,"peers":3,
        "counts_insert_delete_move_attr_splice":workload::counts(&trace),
        "trace_sha256":digest(&serde_json::to_vec(&trace).unwrap())})
    );
    // One unreported warm-up per backend. Alternate the order of measured runs.
    for round in 0..=rounds {
        for idx in 0..2 {
            let (name, data) = if (round + idx) % 2 == 0 {
                ("yrs", workload::run::<YrsStore>(&trace, &order, false))
            } else {
                (
                    "automerge",
                    workload::run::<AutomergeStore>(&trace, &order, false),
                )
            };
            if round > 0 {
                println!("{}", json!({"round":round,"library":name,"result":data}));
            }
        }
    }
}
