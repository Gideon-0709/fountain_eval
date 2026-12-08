//! Complete per-case coverage. Applicability skips are never inferred from execution errors.
use crate::evidence::Record;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Skip {
    pub code: String,
    pub reason: String,
}

pub fn report(record: &Record) -> Value {
    let Some(recipe) = &record.recipe else {
        return json!({"status":"not_planned","cases":[],"reason":"Test content has not been resolved"});
    };
    // Source resolution can stop after loading the catalog but before applying
    // the selected scheme and interface's applicability rules.
    if record.stage == "resolve"
        && recipe
            .checks
            .values()
            .all(|check| check.skip.is_none() && check.measurement_skip.is_none())
    {
        return json!({"status":"not_planned","cases":[],"reason":"Component applicability has not been resolved"});
    }
    #[derive(Default)]
    struct Counts {
        samples: usize,
        diagnostics: usize,
        timing_failures: usize,
        diagnostic_failures: usize,
    }
    let mut counts = BTreeMap::<&str, Counts>::new();
    for sample in &record.samples {
        counts.entry(&sample.case).or_default().samples += 1;
    }
    for event in &record.diagnostics {
        if let Some(id) = event["case"].as_str() {
            counts.entry(id).or_default().diagnostics += 1;
        }
    }
    for event in &record.execution_failures {
        if let Some(id) = event["case"].as_str() {
            let count = counts.entry(id).or_default();
            if event["phase"] == "diagnose" {
                count.diagnostic_failures += 1;
            } else {
                count.timing_failures += 1;
            }
        }
    }
    let validation_events: BTreeMap<_, _> = record
        .validation
        .iter()
        .filter_map(|e| Some((e["case"].as_str()?, e)))
        .collect();
    let empty = Counts::default();
    let rows: Vec<_> = recipe.checks.iter().map(|(case,check)| {
        let count = counts.get(case.as_str()).unwrap_or(&empty);
        let validation = if let Some(skip) = &check.skip {
            json!({"status":"skipped","reason":skip})
        } else if let Some(event) = validation_events.get(case.as_str()) {
            json!({"status":event["status"],"severity":event["severity"]})
        } else {
            json!({"status":"not_executed","reason":"No completed validation observation; see run status and stage"})
        };
        let measurement = if let Some(skip) = check.skip.as_ref().or(check.measurement_skip.as_ref()) {
            json!({"status":"skipped","reason":skip})
        } else if !check.measured {
            json!({"status":"not_applicable","reason":"This registered check only validates correctness"})
        } else {
            json!({"status":observation_status(count.samples,recipe.repetitions,count.timing_failures),
                "samples":count.samples,"failures":count.timing_failures,"expected_samples":recipe.repetitions,
                "accepted":record.status=="succeeded" && count.samples==recipe.repetitions})
        };
        let diagnostics = if let Some(skip) = &check.skip {
            json!({"status":"skipped","reason":skip})
        } else if !check.measured || check.spec.category=="operation" || check.spec.fresh_process {
            json!({"status":"not_applicable","reason":"Separate stage/resource diagnostics apply to non-fresh chain and workflow cases"})
        } else {
            json!({"status":observation_status(count.diagnostics,crate::content::WORKERS,count.diagnostic_failures),
                "observations":count.diagnostics,"failures":count.diagnostic_failures,"expected":crate::content::WORKERS})
        };
        json!({"case":case,"category":check.spec.category,"family":check.spec.family,"rule":check.rule,
            "validation":validation,"measurement":measurement,"diagnostics":diagnostics})
    }).collect();
    let skipped_validation = rows
        .iter()
        .filter(|r| r["validation"]["status"] == "skipped")
        .count();
    let skipped_measurement = rows
        .iter()
        .filter(|r| r["measurement"]["status"] == "skipped")
        .count();
    let status = if record.status == "succeeded" {
        if skipped_validation + skipped_measurement > 0 {
            "completed_with_skips"
        } else {
            "completed"
        }
    } else if record.stage == "complete"
        && record.status == "failed"
        && rows.iter().all(|row| {
            ["validation", "measurement", "diagnostics"]
                .iter()
                .all(|key| {
                    !matches!(
                        row[*key]["status"].as_str(),
                        Some("not_executed" | "incomplete")
                    )
                })
        })
    {
        "completed_with_failures"
    } else {
        "incomplete"
    };
    json!({"status":status,"registered_cases":rows.len(),"skipped_validation":skipped_validation,
        "skipped_measurement":skipped_measurement,"cases":rows})
}

fn observation_status(observed: usize, expected: usize, failures: usize) -> &'static str {
    if failures > 0 {
        "failed"
    } else if observed == expected {
        "recorded"
    } else if observed > 0 {
        "incomplete"
    } else {
        "not_executed"
    }
}
