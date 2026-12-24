use crate::error::AppError;
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DailyReportsStore {
    #[serde(default)]
    pub reports: BTreeMap<String, Value>,
}

pub fn is_valid_date(date: &str) -> bool {
    date.len() == 10 && NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
}

pub fn normalize_lang_block(val: Option<&Value>, lang: &str) -> Result<Value, AppError> {
    let obj = val.and_then(Value::as_object).ok_or_else(|| {
        AppError::BadRequest(format!(
            "Le champ \"{lang}\" doit être un objet {{ features, modules, security }}."
        ))
    })?;
    let mut out = Map::new();
    for key in ["features", "modules", "security"] {
        match obj.get(key) {
            None => {
                out.insert(key.to_string(), Value::Array(Vec::new()));
            }
            Some(Value::Array(arr)) => {
                out.insert(key.to_string(), Value::Array(arr.clone()));
            }
            Some(_) => {
                return Err(AppError::BadRequest(format!(
                    "Le champ \"{lang}.{key}\" doit être un tableau."
                )));
            }
        }
    }
    Ok(Value::Object(out))
}

pub fn validate_daily_report_payload(body: &Value) -> Result<(String, Value), AppError> {
    let obj = body
        .as_object()
        .ok_or_else(|| AppError::BadRequest("Corps JSON invalide.".to_string()))?;

    let date = obj
        .get("date")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| is_valid_date(s))
        .ok_or_else(|| {
            AppError::BadRequest(
                "Le champ \"date\" est obligatoire au format YYYY-MM-DD.".to_string(),
            )
        })?
        .to_string();

    let fr = normalize_lang_block(obj.get("fr"), "fr")?;
    let en = normalize_lang_block(obj.get("en"), "en")?;
    let repos: Vec<Value> = obj
        .get("repos")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| Value::String(s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let stats = obj
        .get("stats")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let executive_summary = obj
        .get("executive_summary")
        .or_else(|| obj.get("summary"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let generated_at = obj
        .get("generated_at")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    let mut report_map = Map::new();
    report_map.insert("date".to_string(), Value::String(date.clone()));
    report_map.insert("generated_at".to_string(), Value::String(generated_at));
    if let Some(t) = title {
        report_map.insert("title".to_string(), Value::String(t));
    }
    if let Some(es) = executive_summary {
        report_map.insert("executive_summary".to_string(), Value::String(es));
    }
    report_map.insert("repos".to_string(), Value::Array(repos));
    report_map.insert("stats".to_string(), stats);
    report_map.insert("fr".to_string(), fr);
    report_map.insert("en".to_string(), en);

    let report = Value::Object(report_map);

    Ok((date, report))
}

pub const LD_STREAMS: &[&str] = &[
    "antigravity_llm_usage",
    "antigravity_tool_calls",
    "ai_code_metrics",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdMissionScore {
    pub agent: String,
    pub mission_id: String,
    pub cost_per_success_eur: f64,
    pub lead_time_min: f64,
    pub sit_first_pass_rate: f64,
    pub rework_rate: f64,
    pub recommended_skill_tuning: String,
    pub total_runs: u64,
    pub successful_runs: u64,
    pub tool_calls: u64,
    pub total_cost_eur: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LdScoresSummary {
    pub total_missions: usize,
    pub avg_cost_per_success_eur: f64,
    pub avg_lead_time_min: f64,
    pub avg_sit_first_pass_rate: f64,
    pub avg_rework_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdScoresResponse {
    pub generated_at: String,
    pub source: String,
    pub telemetry_available: bool,
    pub streams: Vec<String>,
    pub scores: Vec<LdMissionScore>,
    pub summary: LdScoresSummary,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Default)]
struct MissionAccum {
    total_cost_eur: f64,
    total_runs: u64,
    successful_runs: u64,
    lead_time_sum_min: f64,
    lead_time_count: u64,
    tool_calls: u64,
    sit_total: u64,
    sit_first_pass: u64,
    rework_total: u64,
    rework_events: u64,
}

fn value_as_f64(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn value_as_str<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(s) = obj.get(*key).and_then(Value::as_str).map(str::trim)
            && !s.is_empty()
        {
            return Some(s);
        }
    }
    None
}

fn round2(val: f64) -> f64 {
    if !val.is_finite() {
        return 0.0;
    }
    (val * 100.0).round() / 100.0
}

fn round4(val: f64) -> f64 {
    if !val.is_finite() {
        return 0.0;
    }
    (val * 10_000.0).round() / 10_000.0
}

pub fn recommend_skill_tuning(
    sit_first_pass_rate: f64,
    rework_rate: f64,
    cost_per_success_eur: f64,
    lead_time_min: f64,
) -> &'static str {
    if sit_first_pass_rate < 0.70 {
        "Tighten SIT preflight checks & pin stricter runbook skill"
    } else if rework_rate > 0.30 {
        "Add review checklist skill & decompose mission scope"
    } else if cost_per_success_eur > 1.00 {
        "Downgrade default tier to small/medium frugality profile"
    } else if lead_time_min > 60.0 {
        "Enable targeted test-loop skill & bounded context reads"
    } else {
        "Optimal — keep current skill profile"
    }
}

pub fn compute_ld_scores(
    llm_rows: &[Value],
    tool_rows: &[Value],
    code_rows: &[Value],
) -> LdScoresResponse {
    let mut acc: BTreeMap<(String, String), MissionAccum> = BTreeMap::new();

    for row in llm_rows {
        let Some(obj) = row.as_object() else {
            continue;
        };
        let agent = value_as_str(obj, &["agent", "agent_name", "actor"])
            .unwrap_or("unknown")
            .to_string();
        let mission_id = value_as_str(obj, &["mission_id", "job_id", "issue_id"])
            .unwrap_or("unscoped")
            .to_string();
        let entry = acc.entry((agent, mission_id)).or_default();

        let cost = value_as_f64(obj.get("cost_eur"))
            .or_else(|| value_as_f64(obj.get("cost_usd")).map(|usd| usd * 0.92))
            .unwrap_or(0.0);
        entry.total_cost_eur += cost.max(0.0);
        entry.total_runs += 1;

        let status = value_as_str(obj, &["status", "outcome"]).unwrap_or("");
        let is_success = matches!(
            status.to_ascii_lowercase().as_str(),
            "ok" | "success" | "succeeded" | "completed"
        ) || obj.get("success").and_then(Value::as_bool) == Some(true);
        if is_success {
            entry.successful_runs += 1;
        }

        if let Some(lt) = value_as_f64(obj.get("lead_time_min"))
            .or_else(|| value_as_f64(obj.get("duration_ms")).map(|ms| ms / 60_000.0))
            .or_else(|| value_as_f64(obj.get("duration_sec")).map(|s| s / 60.0))
            && lt >= 0.0
        {
            entry.lead_time_sum_min += lt;
            entry.lead_time_count += 1;
        }
    }

    for row in tool_rows {
        let Some(obj) = row.as_object() else {
            continue;
        };
        let agent = value_as_str(obj, &["agent", "agent_name", "actor"])
            .unwrap_or("unknown")
            .to_string();
        let mission_id = value_as_str(obj, &["mission_id", "job_id", "issue_id"])
            .unwrap_or("unscoped")
            .to_string();
        let entry = acc.entry((agent, mission_id)).or_default();
        let count = obj
            .get("call_count")
            .or_else(|| obj.get("count"))
            .and_then(Value::as_u64)
            .unwrap_or(1);
        entry.tool_calls += count;
    }

    for row in code_rows {
        let Some(obj) = row.as_object() else {
            continue;
        };
        let agent = value_as_str(obj, &["agent", "agent_name", "actor"])
            .unwrap_or("unknown")
            .to_string();
        let mission_id = value_as_str(obj, &["mission_id", "job_id", "issue_id"])
            .unwrap_or("unscoped")
            .to_string();
        let entry = acc.entry((agent, mission_id)).or_default();

        if let Some(passed) = obj.get("sit_first_pass").and_then(Value::as_bool) {
            entry.sit_total += 1;
            if passed {
                entry.sit_first_pass += 1;
            }
        }
        if let Some(rework) = obj.get("rework").and_then(Value::as_bool) {
            entry.rework_total += 1;
            if rework {
                entry.rework_events += 1;
            }
        }
        if let Some(rework_count) = obj.get("rework_count").and_then(Value::as_u64) {
            entry.rework_total = entry.rework_total.max(1);
            entry.rework_events += rework_count;
        }
        if let Some(lt) = value_as_f64(obj.get("lead_time_min"))
            && lt >= 0.0
        {
            entry.lead_time_sum_min += lt;
            entry.lead_time_count += 1;
        }
    }

    let mut scores: Vec<LdMissionScore> = acc
        .into_iter()
        .map(|((agent, mission_id), m)| {
            let cost_per_success_eur = if m.successful_runs > 0 {
                round4(m.total_cost_eur / m.successful_runs as f64)
            } else {
                round4(m.total_cost_eur)
            };
            let lead_time_min = if m.lead_time_count > 0 {
                round2(m.lead_time_sum_min / m.lead_time_count as f64)
            } else {
                0.0
            };
            let sit_first_pass_rate = if m.sit_total > 0 {
                round4(m.sit_first_pass as f64 / m.sit_total as f64)
            } else if m.total_runs > 0 {
                round4(m.successful_runs as f64 / m.total_runs as f64)
            } else {
                0.0
            };
            let rework_rate = if m.rework_total > 0 {
                round4((m.rework_events as f64 / m.rework_total as f64).min(1.0))
            } else if m.total_runs > 0 {
                round4((m.total_runs - m.successful_runs) as f64 / m.total_runs as f64)
            } else {
                0.0
            };
            let recommended_skill_tuning = recommend_skill_tuning(
                sit_first_pass_rate,
                rework_rate,
                cost_per_success_eur,
                lead_time_min,
            )
            .to_string();

            LdMissionScore {
                agent,
                mission_id,
                cost_per_success_eur,
                lead_time_min,
                sit_first_pass_rate,
                rework_rate,
                recommended_skill_tuning,
                total_runs: m.total_runs,
                successful_runs: m.successful_runs,
                tool_calls: m.tool_calls,
                total_cost_eur: round4(m.total_cost_eur),
            }
        })
        .collect();

    scores.sort_by(|a, b| a.agent.cmp(&b.agent).then(a.mission_id.cmp(&b.mission_id)));

    let summary = if scores.is_empty() {
        LdScoresSummary::default()
    } else {
        let n = scores.len() as f64;
        LdScoresSummary {
            total_missions: scores.len(),
            avg_cost_per_success_eur: round4(
                scores.iter().map(|s| s.cost_per_success_eur).sum::<f64>() / n,
            ),
            avg_lead_time_min: round2(scores.iter().map(|s| s.lead_time_min).sum::<f64>() / n),
            avg_sit_first_pass_rate: round4(
                scores.iter().map(|s| s.sit_first_pass_rate).sum::<f64>() / n,
            ),
            avg_rework_rate: round4(scores.iter().map(|s| s.rework_rate).sum::<f64>() / n),
        }
    };

    LdScoresResponse {
        generated_at: Utc::now().to_rfc3339(),
        source: "openobserve".to_string(),
        telemetry_available: true,
        streams: LD_STREAMS.iter().map(|s| (*s).to_string()).collect(),
        scores,
        summary,
        error: None,
    }
}

pub fn unavailable_ld_scores(error: String) -> LdScoresResponse {
    LdScoresResponse {
        generated_at: Utc::now().to_rfc3339(),
        source: "openobserve_unavailable".to_string(),
        telemetry_available: false,
        streams: LD_STREAMS.iter().map(|s| (*s).to_string()).collect(),
        scores: Vec::new(),
        summary: LdScoresSummary::default(),
        error: Some(error),
    }
}
