//! Storage compatibility fixture only. Never publish to a live database.
#![allow(non_snake_case)]
use spacetimedb::{CaseConversionPolicy, ReducerContext};
#[spacetimedb::settings]
const CASE_CONVERSION_POLICY: CaseConversionPolicy = CaseConversionPolicy::None;
#[path = "../src/tables.rs"]
mod tables;

// The test stores a job one day ahead and finishes in seconds. Reject execution
// rather than pretending to preserve behavior that this fixture does not test.
#[spacetimedb::reducer(name = "trainbot_run_trainbot_job")]
pub fn run_trainbot_job(_ctx: &ReducerContext, arg: tables::TrainbotJob) -> Result<(), String> {
    let _ = arg;
    Err("schema proof cannot execute scheduled effects".into())
}
