//! Install Gladiator's `watch` as a macOS launchd user service, so it starts on boot and is
//! restarted if it dies — essential when the box (and the agent) reboot. Mirrors OpenClaw's own
//! `onboard --install-daemon`.

use crate::store;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const LABEL: &str = "com.gladiator.watch";

fn plist_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "no HOME".to_string())?;
    Ok(PathBuf::from(home)
        .join("Library/LaunchAgents")
        .join(format!("{}.plist", LABEL)))
}

pub fn plist_content(auto_restore: bool) -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .to_string();
    let home = std::env::var("HOME").map_err(|_| "no HOME".to_string())?;
    store::ensure_home();
    let out_log = store::home().join("daemon.out.log");
    let err_log = store::home().join("daemon.err.log");

    let mut args = format!(
        "    <string>{}</string>\n    <string>watch</string>\n",
        exe
    );
    if auto_restore {
        args.push_str("    <string>--auto-restore</string>\n");
    }

    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key>
  <array>
{args}  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>EnvironmentVariables</key>
  <dict>
    <key>PATH</key><string>/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin</string>
    <key>HOME</key><string>{home}</string>
  </dict>
  <key>StandardOutPath</key><string>{out}</string>
  <key>StandardErrorPath</key><string>{err}</string>
</dict>
</plist>
"#,
        label = LABEL,
        args = args,
        home = home,
        out = out_log.display(),
        err = err_log.display()
    ))
}

pub fn install(auto_restore: bool) -> Result<String, String> {
    let plist = plist_path()?;
    fs::create_dir_all(plist.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&plist, plist_content(auto_restore)?).map_err(|e| e.to_string())?;
    let p = plist.to_string_lossy().to_string();
    // Reload cleanly: unload if already present, then load.
    let _ = Command::new("launchctl").args(["unload", &p]).output();
    let out = Command::new("launchctl")
        .args(["load", "-w", &p])
        .output()
        .map_err(|e| format!("launchctl not found: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "launchctl load failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(p)
}

pub fn uninstall() -> Result<String, String> {
    let plist = plist_path()?;
    let p = plist.to_string_lossy().to_string();
    if !plist.exists() {
        return Err("daemon not installed".into());
    }
    let _ = Command::new("launchctl").args(["unload", "-w", &p]).output();
    fs::remove_file(&plist).map_err(|e| e.to_string())?;
    Ok(p)
}
