use crate::notify::NotificationMessage;
use serde_json::{json, Value};
use std::time::Duration;

pub const KINDS: [&str; 9] = [
    "wecom",
    "dingtalk",
    "feishu",
    "discord",
    "slack",
    "bark",
    "serverchan",
    "gotify",
    "ntfy",
];

pub fn valid(config: &Value) -> bool {
    config["url"]
        .as_str()
        .and_then(|s| url::Url::parse(s).ok())
        .is_some_and(|u| {
            u.scheme() == "https"
                && u.host_str().is_some()
                && u.username().is_empty()
                && u.password().is_none()
                && u.fragment().is_none()
        })
}

pub async fn send(kind: &str, config: &Value, msg: &NotificationMessage) -> Result<(), String> {
    let url = config["url"].as_str().ok_or("Missing URL")?;
    let title = format!("Nodvanta · {} · {}", msg.status, msg.rule_name);
    let text = format!("{}\n{}\n{}", title, msg.message, msg.timestamp);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Client error")?;
    let mut request = client.post(url);
    request=match kind{
  "wecom"|"dingtalk"=>request.json(&json!({"msgtype":"text","text":{"content":text}})),
  "feishu"=>request.json(&json!({"msg_type":"text","content":{"text":text}})),
  "discord"=>request.json(&json!({"content":text.chars().take(1900).collect::<String>(),"allowed_mentions":{"parse":[]}})),
  "slack"=>request.json(&json!({"text":text,"mrkdwn":false})),
  "bark"=>request.json(&json!({"title":title,"body":msg.message})),
  "serverchan"=>request.form(&[("title",title),("desp",msg.message.clone())]),
  "gotify"=>request.json(&json!({"title":title,"message":msg.message,"priority":5})),
  "ntfy"=>request.body(text),
  _=>return Err("Unknown channel".into())
 };
    if let Some(token) = config["token"].as_str().filter(|s| !s.is_empty()) {
        request = if kind == "gotify" {
            request.header("X-Gotify-Key", token)
        } else {
            request.bearer_auth(token)
        };
    }
    let response = request.send().await.map_err(|_| "Transport failure")?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    if kind == "discord" {
        return Ok(());
    }
    if kind == "slack" {
        return if response.text().await.unwrap_or_default().trim() == "ok" {
            Ok(())
        } else {
            Err("Slack rejected message".into())
        };
    }
    let json = response
        .json::<Value>()
        .await
        .map_err(|_| "Invalid response")?;
    let ok = match kind {
        "wecom" | "dingtalk" => json["errcode"] == 0,
        "feishu" => json["code"] == 0 || json["StatusCode"] == 0,
        "serverchan" => json["code"] == 0,
        "bark" => json["code"] == 200,
        "gotify" | "ntfy" => !json["id"].is_null(),
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err("Provider rejected message".into())
    }
}
