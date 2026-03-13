use anyhow::Result;
use loopgrad_starter_support::{parse_cli_args, run_family, write_summary};

const STARTER_FAMILY: &str = "robotics-near-collision";

fn main() -> Result<()> {
    run()
}

fn run() -> Result<()> {
    // Every starter consumes one fixture and writes one summary artifact.
    let (fixture, output) = parse_cli_args()?;

    // Family-specific logic lives in the shared support crate so the Rust and
    // Python starter variants stay aligned on one contract.
    let summary = run_family(STARTER_FAMILY, &fixture)?;

    // Write the machine-readable artifact first, then print the same payload
    // for developers running the starter manually.
    write_summary(&output, &summary)?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
