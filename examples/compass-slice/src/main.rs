//! Runnable demo: ingest evidence with the hosted clock, verify the chain, and
//! evaluate Compass's controls over it. Run with `cargo run -p compass-slice`.

use std::time::Duration;

use compass_slice::{Control, Event, ingest};
use themelio::clock::SystemClock;
use themelio::foundation::audit::verify_chain;
use themelio::foundation::time::Clock;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Compass's control catalogue — product policy, not spine types.
    let controls = [
        Control {
            id: "MiFID-RTS25-CLOCK-HFT",
            description: "RTS 25 timestamp divergence ≤ 100 µs (HFT tier)",
            max_divergence: Duration::from_micros(100),
        },
        Control {
            id: "MiFID-RTS25-CLOCK-RFQ",
            description: "RTS 25 timestamp divergence ≤ 1 s (RFQ/voice tier)",
            max_divergence: Duration::from_secs(1),
        },
    ];

    // Ingest business events, each stamped by the hosted clock, into a real
    // BLAKE3 audit chain.
    let clock = SystemClock::new();
    let events = vec![
        Event::new("user:alice", "submit-transaction-report"),
        Event::new("svc:matching-engine", "execute-order"),
        Event::new("user:bob", "amend-transaction-report"),
    ];
    let chain = ingest(&clock, events)?;

    // Integrity (M1): the chain verifies independently of how trustworthy the
    // clock was.
    verify_chain(&chain)?;
    println!("ingested {} audit entries; chain verifies ✓", chain.len());
    println!(
        "hosted clock traceability: {:?}\n",
        clock.now().traceability
    );

    // Evaluate each control over the evidence and print the verdict.
    for control in &controls {
        let report = control.evaluate(&chain);
        let verdict = if report.satisfied { "PASS" } else { "FAIL" };
        println!(
            "[{verdict}] {} — {} ({}/{} entries within bound)",
            report.control_id,
            control.description,
            report
                .entries_evaluated
                .saturating_sub(report.violations.len()),
            report.entries_evaluated,
        );
        if !report.satisfied {
            println!("        violations at sequences: {:?}", report.violations);
        }
    }

    println!(
        "\nfinding: every product concept above (Control, ComplianceReport, Event,\n\
         the regulation→tier mapping) lives in this consumer — the spine grew no\n\
         product-shaped type to make this work."
    );
    Ok(())
}
