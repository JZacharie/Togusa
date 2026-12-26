use crate::domain::report::{
    LD_STREAMS, LdScoresSummary, compute_ld_scores, is_valid_date, unavailable_ld_scores,
    validate_daily_report_payload,
};
use crate::error::AppError;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct DailyReportQuery {
    pub date: Option<String>,
}

fn verify_bearer(headers: &HeaderMap, expected: Option<&str>) -> bool {
    let Some(secret) = expected.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(token) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) else {
        return false;
    };
    let provided = token.trim();
    if provided.len() != secret.len() {
        return false;
    }
    provided
        .bytes()
        .zip(secret.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

pub async fn get_daily_report(
    State(state): State<AppState>,
    Query(query): Query<DailyReportQuery>,
) -> Result<Json<Value>, AppError> {
    let store = state.reports_repo.load_store()?;
    let mut dates: Vec<String> = store.reports.keys().cloned().collect();
    dates.sort_by(|a, b| b.cmp(a));

    if let Some(date_param) = query.date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !is_valid_date(date_param) {
            return Err(AppError::BadRequest(
                "Paramètre date invalide (format attendu : YYYY-MM-DD).".to_string(),
            ));
        }
        return match store.reports.get(date_param) {
            Some(report) => Ok(Json(json!({
                "date": date_param,
                "dates": dates,
                "report": report,
            }))),
            None => Err(AppError::Upstream {
                status: StatusCode::NOT_FOUND,
                message: "Rapport introuvable pour cette date.".to_string(),
                details: Some(json!({ "date": date_param, "dates": dates })),
            }),
        };
    }

    let latest_date = dates.first().cloned();
    let report = latest_date
        .as_ref()
        .and_then(|d| store.reports.get(d))
        .cloned();
    Ok(Json(json!({
        "date": latest_date,
        "dates": dates,
        "report": report,
    })))
}

pub async fn post_daily_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, AppError> {
    if !verify_bearer(&headers, state.config.amaraki_api_key.as_deref()) {
        return Err(AppError::Upstream {
            status: StatusCode::UNAUTHORIZED,
            message: "Unauthorized".to_string(),
            details: None,
        });
    }

    let (date, report) = validate_daily_report_payload(&body)?;
    let mut store = state.reports_repo.load_store()?;
    store.reports.insert(date.clone(), report.clone());
    state.reports_repo.save_store(&store)?;

    let mut dates: Vec<String> = store.reports.keys().cloned().collect();
    dates.sort_by(|a, b| b.cmp(a));

    Ok(Json(json!({
        "ok": true,
        "date": date,
        "dates": dates,
        "report": report,
    })))
}

#[derive(Deserialize, Default)]
pub struct LdScoresQuery {
    pub agent: Option<String>,
    pub mission_id: Option<String>,
    pub hours: Option<u64>,
}

fn stream_sql(stream: &str) -> String {
    match stream {
        "antigravity_llm_usage" => {
            r#"SELECT _timestamp, "user", hostname, surface, model, conversation_id, event, error, termination_reason, duration_ms, input_tokens, output_tokens, cache_read_tokens, thinking_tokens, tests_run_count, tests_passed_count, lints_run_count, lints_passed_count FROM "antigravity_llm_usage" WHERE event IN ('post_invocation', 'agent_stop') ORDER BY _timestamp DESC LIMIT 500"#
                .to_string()
        }
        "antigravity_tool_calls" => {
            r#"SELECT _timestamp, "user", hostname, conversation_id, tool_name, duration_ms, has_error, is_test, is_lint, subagent_role, subagent_type, skill_name FROM "antigravity_tool_calls" ORDER BY _timestamp DESC LIMIT 500"#
                .to_string()
        }
        "ai_code_metrics" => {
            r#"SELECT _timestamp, "user", hostname, client, source, model, conversation_id, event, passed, tests_run_count, tests_passed_count, test_success_rate, lints_run_count, lints_passed_count, lint_success_rate, duration_ms, response_time_ms FROM "ai_code_metrics" ORDER BY _timestamp DESC LIMIT 500"#
                .to_string()
        }
        _ => format!(r#"SELECT * FROM "{stream}" ORDER BY _timestamp DESC LIMIT 500"#),
    }
}

async fn execute_openobserve_sql(
    state: &AppState,
    base_url: &str,
    stream: &str,
    sql: &str,
    start_us: i64,
    end_us: i64,
    size: usize,
) -> Result<Vec<Value>, (Option<u16>, String)> {
    let org = &state.config.openobserve_org;
    let url = format!("{base_url}/api/{org}/_search?type=logs");
    let body = json!({
        "query": {
            "sql": sql,
            "start_time": start_us,
            "end_time": end_us,
            "from": 0,
            "size": size
        }
    });

    let mut req = state.http.post(&url).json(&body);
    if let Some(auth) = state.config.openobserve_auth_header.as_deref() {
        req = req.header(header::AUTHORIZATION, auth);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| (None, format!("OpenObserve unreachable for {stream}: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        return Err((
            Some(status.as_u16()),
            format!("OpenObserve HTTP {} for {stream}", status.as_u16()),
        ));
    }
    let payload: Value = resp
        .json()
        .await
        .map_err(|e| (None, format!("Invalid JSON from OpenObserve ({stream}): {e}")))?;
    Ok(payload
        .get("hits")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

async fn query_openobserve_stream(
    state: &AppState,
    base_url: &str,
    stream: &str,
    start_us: i64,
    end_us: i64,
) -> Result<Vec<Value>, String> {
    let sql = stream_sql(stream);
    match execute_openobserve_sql(state, base_url, stream, &sql, start_us, end_us, 500).await {
        Ok(hits) => Ok(hits),
        Err((Some(400), _)) => {
            let fallback_sql = format!(r#"SELECT * FROM "{stream}" ORDER BY _timestamp DESC LIMIT 200"#);
            execute_openobserve_sql(state, base_url, stream, &fallback_sql, start_us, end_us, 200)
                .await
                .map_err(|(_, msg)| msg)
        }
        Err((_, msg)) => Err(msg),
    }
}

pub async fn get_ld_scores(
    State(state): State<AppState>,
    Query(query): Query<LdScoresQuery>,
) -> Result<Json<Value>, AppError> {
    let Some(base_url) = state.config.openobserve_url.as_deref() else {
        let resp = unavailable_ld_scores(
            "OPENOBSERVE_URL non configuré : impossible de charger les métriques RH/L&D."
                .to_string(),
        );
        return Ok(Json(serde_json::to_value(resp).unwrap_or_else(|_| json!({}))));
    };

    let hours = query.hours.unwrap_or(168).clamp(1, 2160) as i64;
    let end_us = Utc::now().timestamp_micros();
    let start_us = end_us - hours * 3600 * 1_000_000;

    let mut rows_by_stream: Vec<Vec<Value>> = Vec::with_capacity(LD_STREAMS.len());
    let mut errors: Vec<String> = Vec::new();
    let mut any_ok = false;

    for stream in LD_STREAMS {
        match query_openobserve_stream(&state, base_url, stream, start_us, end_us).await {
            Ok(hits) => {
                any_ok = true;
                rows_by_stream.push(hits);
            }
            Err(err) => {
                tracing::warn!(stream, error = %err, "OpenObserve stream query failed");
                errors.push(err);
                rows_by_stream.push(Vec::new());
            }
        }
    }

    if !any_ok {
        let resp = unavailable_ld_scores(errors.join(" | "));
        return Ok(Json(serde_json::to_value(resp).unwrap_or_else(|_| json!({}))));
    }

    let llm_rows = rows_by_stream.first().map(Vec::as_slice).unwrap_or(&[]);
    let tool_rows = rows_by_stream.get(1).map(Vec::as_slice).unwrap_or(&[]);
    let code_rows = rows_by_stream.get(2).map(Vec::as_slice).unwrap_or(&[]);

    let mut result = compute_ld_scores(llm_rows, tool_rows, code_rows);

    let agent_filter = query
        .agent
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let mission_filter = query
        .mission_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    if agent_filter.is_some() || mission_filter.is_some() {
        result.scores.retain(|s| {
            let ok_agent = agent_filter
                .as_deref()
                .is_none_or(|f| s.agent.to_ascii_lowercase().contains(f));
            let ok_mission = mission_filter
                .as_deref()
                .is_none_or(|f| s.mission_id.to_ascii_lowercase().contains(f));
            ok_agent && ok_mission
        });

        let n = result.scores.len();
        result.summary = if n == 0 {
            LdScoresSummary::default()
        } else {
            let nf = n as f64;
            LdScoresSummary {
                total_missions: n,
                avg_cost_per_success_eur: ((result
                    .scores
                    .iter()
                    .map(|s| s.cost_per_success_eur)
                    .sum::<f64>()
                    / nf)
                    * 10_000.0)
                    .round()
                    / 10_000.0,
                avg_lead_time_min: ((result
                    .scores
                    .iter()
                    .map(|s| s.lead_time_min)
                    .sum::<f64>()
                    / nf)
                    * 100.0)
                    .round()
                    / 100.0,
                avg_sit_first_pass_rate: ((result
                    .scores
                    .iter()
                    .map(|s| s.sit_first_pass_rate)
                    .sum::<f64>()
                    / nf)
                    * 10_000.0)
                    .round()
                    / 10_000.0,
                avg_rework_rate: ((result
                    .scores
                    .iter()
                    .map(|s| s.rework_rate)
                    .sum::<f64>()
                    / nf)
                    * 10_000.0)
                    .round()
                    / 10_000.0,
            }
        };
    }

    if !errors.is_empty() {
        result.error = Some(errors.join(" | "));
    }

    Ok(Json(serde_json::to_value(result).unwrap_or_else(|_| json!({}))))
}
