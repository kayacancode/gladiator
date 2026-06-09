//! Telegram push alerts via curl — keeps Gladiator zero-dependency (std has no TLS).
//! Bot API is a plain HTTPS POST: https://core.telegram.org/bots/api#sendmessage

use crate::store;
use crate::transparency;
use std::process::Command;

pub fn configured() -> bool {
    store::load_notify().is_some()
}

/// Send a message to the configured Telegram chat. Returns Err if not configured or the API rejects.
pub fn send(text: &str) -> Result<(), String> {
    let n = store::load_notify()
        .ok_or("no Telegram configured -- run `gladiator alert telegram --token T --chat ID`")?;
    let url = format!("https://api.telegram.org/bot{}/sendMessage", n.token);
    // Args (not a shell string) -> no injection; --data-urlencode handles special chars.
    let out = Command::new("curl")
        .args([
            "-s",
            "--max-time",
            "15",
            "-X",
            "POST",
            &url,
            "--data-urlencode",
            &format!("chat_id={}", n.chat),
            "--data-urlencode",
            &format!("text={}", text),
        ])
        .output()
        .map_err(|e| format!("curl failed (is curl installed?): {}", e))?;
    transparency::record("NOTIFY", "telegram", &format!("{} bytes", text.len()));
    let body = String::from_utf8_lossy(&out.stdout);
    if body.contains("\"ok\":true") {
        Ok(())
    } else {
        Err(format!("Telegram API error: {}", body.trim()))
    }
}
