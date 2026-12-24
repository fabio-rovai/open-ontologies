// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! **Record counts and run times for a tracked key and chain (#529).**
//!
//! Ignored, because it measures rather than checks. Run it on a release build:
//!
//! ```text
//! cargo test --release --test derivation_product_form_measure_test -- --ignored --nocapture
//! ```
//!
//! It prints one tab-separated row per case: the graph, how many triples it
//! asserts, the fastest and median of three untracked runs, the same for a
//! tracked run (or the refusal it met), the ledger's records in all and for
//! `prp-key` and `prp-spo2`, and the time to withdraw one key value or one
//! first link. It reads only what the ledger has always exposed, so the same
//! file measures the code before and after the product form.

mod product_form;

use open_ontologies::graph::GraphStore;
use open_ontologies::reason::{InferenceTarget, Reasoner};
use open_ontologies::temporal::ScopeRequest;
use product_form::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

const RUNS: usize = 3;

fn tracked(g: &Arc<GraphStore>) -> anyhow::Result<String> {
    Reasoner::run_scoped_with_tracking(
        g,
        "owl-rl",
        true,
        InferenceTarget::DefaultGraph,
        None,
        &ScopeRequest::Unscoped,
        true,
    )
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

/// The fastest and the median of `RUNS` timings.
fn spread(mut times: Vec<Duration>) -> String {
    times.sort();
    format!("{}/{}", ms(times[0]), ms(times[times.len() / 2]))
}

fn measure(name: &str, triples: &[Spelled], withdrawn: &Spelled) {
    let mut untracked = Vec::new();
    for _ in 0..RUNS {
        let g = store(triples);
        let start = Instant::now();
        Reasoner::run(&g, "owl-rl", true).expect("an untracked run completes");
        untracked.push(start.elapsed());
    }
    let mut times = Vec::new();
    let mut withdrawals = Vec::new();
    let mut outcome = String::from("tracked");
    let mut counts = (0, 0, 0);
    for _ in 0..RUNS {
        let g = store(triples);
        let start = Instant::now();
        let run = tracked(&g);
        times.push(start.elapsed());
        match run {
            Err(e) => {
                let said = e.to_string();
                outcome = format!("refused: {}", said.split('.').next().unwrap_or(&said));
            }
            Ok(_) => {
                let ledger = g.ledger().expect("the ledger reads").expect("a ledger");
                let of = |rule: &str| {
                    ledger
                        .derivations
                        .values()
                        .filter(|d| d.rule == rule)
                        .count()
                };
                counts = (ledger.derivations.len(), of("prp-key"), of("prp-spo2"));
                let start = Instant::now();
                g.retract_assertions(std::slice::from_ref(withdrawn))
                    .expect("the withdrawal commits");
                withdrawals.push(start.elapsed());
            }
        }
    }
    let withdrawal = if withdrawals.is_empty() {
        "-".to_string()
    } else {
        spread(withdrawals)
    };
    println!(
        "{name}\t{}\t{}\t{}\t{outcome}\t{}\t{}\t{}\t{withdrawal}",
        triples.len(),
        spread(untracked),
        spread(times),
        counts.0,
        counts.1,
        counts.2,
    );
}

#[test]
#[ignore = "a measurement, run on a release build with --ignored --nocapture"]
fn measure_tracked_keys_and_chains() {
    println!(
        "case\tasserted\tuntracked_ms(min/median)\ttracked_ms(min/median)\toutcome\t\
         ledger_records\tprp_key_records\tprp_spo2_records\twithdraw_ms(min/median)"
    );
    let value = t(&ex("x"), &ex("p0"), &ex("v0_0"));
    let link = t(&ex("a"), &ex("r"), &ex("m1_0"));
    for shared in [3, 8, 16] {
        measure(
            &format!("key({shared}): {shared}^6 tuples a direction"),
            &wide_key(shared),
            &value,
        );
    }
    for width in [3, 8, 16] {
        measure(
            &format!("chain({width}): {width}^5 paths"),
            &wide_chain(width),
            &link,
        );
    }
}
