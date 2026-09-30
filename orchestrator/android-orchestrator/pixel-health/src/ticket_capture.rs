//! Monotonic capture demand/cadence/cleanup policy; Android owns helper and stream effects.
use serde_json::{Value, json};

pub(crate) fn cadence(
    operation: i32,
    mut state: [i64; 4],
    now: i64,
    valid_until: i64,
    proof: bool,
) -> Result<[i64; 6], String> {
    let mut answer = 0;
    let mut error = 0;
    if matches!(operation, 0 | 1 | 3 | 5)
        && !(operation == 1 && (valid_until <= 0 || now <= 0))
        && state[2] != 0
        && now > state[3]
    {
        state[2] = 0;
        state[3] = 0;
    }
    match operation {
        0 => {
            answer = if state[1] != 0 && state[2] == 0 && !proof {
                -1
            } else {
                state[0].wrapping_sub(now).max(0)
            };
        }
        1 => {
            if valid_until > 0 && now > 0 {
                state[1] = 1;
                if valid_until >= now {
                    answer = i64::from(state[2] == 0);
                    state[2] = 1;
                    state[3] = state[3].max(valid_until);
                }
            }
        }
        2 => {
            state[1] = 1;
            state[2] = 0;
            state[3] = 0;
        }
        3 => {
            if state[1] != 0 && state[2] != 0 {
                state[2] = 0;
                state[3] = 0;
                answer = 1;
            }
        }
        4 => {
            state[0] = state[0].max(now.wrapping_add(1_000));
        }
        5 => {
            if state[1] != 0 && state[2] == 0 && !proof {
                error = 1;
            } else if now < state[0] {
                error = 2;
            } else {
                if state[1] != 0 && state[2] != 0 {
                    state[2] = 0;
                    state[3] = 0;
                }
                state[0] = now.wrapping_add(1_000);
            }
        }
        _ => return Err("unknown capture cadence operation".into()),
    }
    Ok([state[0], state[1], state[2], state[3], answer, error])
}

pub(crate) fn decide(operation: &str, payload: &str) -> Result<Value, String> {
    let args: Value = if operation == "parse_demand" {
        match crate::ticket_command::parse(payload) {
            Ok(value) => value,
            Err(()) => return Ok(Value::Null),
        }
    } else {
        serde_json::from_str(payload).map_err(|_| "invalid capture policy input")?
    };
    let number = |key: &str| {
        args[key]
            .as_i64()
            .ok_or_else(|| format!("missing capture {key}"))
    };
    match operation {
        "parse_demand" => {
            let Some(object) = args.as_object() else {
                return Ok(Value::Null);
            };
            let fields = ["type", "version", "streamEpoch", "generation", "ttlMillis"];
            if object.len() != fields.len()
                || fields.iter().any(|key| !object.contains_key(*key))
                || args["type"] != "S:capture_demand"
            {
                return Ok(Value::Null);
            }
            let positive = |key: &str| {
                args[key]
                    .as_str()
                    .filter(|value| value.starts_with("L:"))
                    .and_then(|_| crate::ticket_command::integer_long(&args[key]))
                    .filter(|v| (1..=9_007_199_254_740_991).contains(v))
            };
            let (Some(epoch), Some(generation)) = (positive("streamEpoch"), positive("generation"))
            else {
                return Ok(Value::Null);
            };
            if positive("version") != Some(1) || positive("ttlMillis") != Some(2_500) {
                return Ok(Value::Null);
            }
            Ok(json!({"streamEpoch":epoch,"generation":generation,"ttlMillis":2_500}))
        }
        "admit_demand" => {
            let current = number("currentEpoch")?;
            let generation = number("generation")?;
            let received = number("received")?;
            let valid = received.wrapping_add(number("ttlMillis")?);
            let answer = if current <= 0 || number("epoch")? != current {
                "WRONG_EPOCH"
            } else if generation <= number("lastGeneration")? {
                "NON_MONOTONIC_GENERATION"
            } else if received <= 0 || valid < received || number("now")? > valid {
                "EXPIRED"
            } else {
                "ACCEPTED"
            };
            Ok(json!({"answer":answer,"validUntil":valid}))
        }
        "cleanup" => {
            let expected = args["expectedGeneration"].as_i64();
            let answer = if args["streamActive"] != true
                || number("clientCount")? != 0
                || expected.is_some_and(|generation| {
                    generation <= 0 || Some(generation) != args["currentGeneration"].as_i64()
                }) {
                "DROP"
            } else if ["start", "control", "action", "reauth"]
                .iter()
                .any(|key| args[key] == true)
            {
                "RETRY"
            } else {
                "STOP"
            };
            Ok(json!(answer))
        }
        _ => Err("unknown capture policy operation".into()),
    }
}
