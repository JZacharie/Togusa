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
