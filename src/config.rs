use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub type AppConfig = HashMap<String, serde_json::Value>;

fn get_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

pub fn get_config_path() -> Option<PathBuf> {
    let home = get_home_dir()?;
    let dockex_path = home.join(".dockex.json");
    if dockex_path.exists() {
        return Some(dockex_path);
    }
    // Backward compatibility with previous config files
    let shipx_path = home.join(".shipx.json");
    if shipx_path.exists() {
        return Some(shipx_path);
    }
    let legacy_path = home.join(".dockerized.json");
    if legacy_path.exists() {
        return Some(legacy_path);
    }
    Some(dockex_path)
}

pub fn load_config() -> AppConfig {
    if let Some(path) = get_config_path()
        && path.exists()
        && let Ok(content) = fs::read_to_string(&path)
        && let Ok(config) = serde_json::from_str::<AppConfig>(&content)
    {
        return config;
    }
    HashMap::new()
}

pub fn save_config(config: &AppConfig) -> Result<(), std::io::Error> {
    if let Some(home) = get_home_dir() {
        let dockex_path = home.join(".dockex.json");
        let json = serde_json::to_string_pretty(config)?;
        fs::write(dockex_path, json)?;
    }
    Ok(())
}

/// Inserts a CLI-supplied key/value pair into config, coercing `"true"`/`"false"` to booleans.
pub fn set_cli_value(config: &mut AppConfig, key: &str, raw_value: &str) {
    let json_val = if raw_value.eq_ignore_ascii_case("true") {
        serde_json::Value::Bool(true)
    } else if raw_value.eq_ignore_ascii_case("false") {
        serde_json::Value::Bool(false)
    } else {
        serde_json::Value::String(raw_value.to_string())
    };
    config.insert(key.to_string(), json_val);
}

/// Formats a stored config value for `dockex config get <key>` output.
pub fn format_cli_value(config: &AppConfig, key: &str) -> String {
    match config.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => "(not set)".to_string(),
    }
}

/// Returns `true` when config explicitly disables memory flushing (`"flushMemory": false`).
pub fn should_skip_flush(config: &AppConfig) -> bool {
    config
        .get("flushMemory")
        .and_then(serde_json::Value::as_bool)
        .is_some_and(|enabled| !enabled)
}

/// Returns the configured default container engine (`"docker"` or `"podman"`), defaulting to `"docker"`.
pub fn configured_engine(config: &AppConfig) -> &str {
    config
        .get("engine")
        .and_then(serde_json::Value::as_str)
        .filter(|e| *e == "podman" || *e == "docker")
        .unwrap_or("docker")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_value_roundtrip_and_booleans() {
        let mut cfg = AppConfig::new();
        set_cli_value(&mut cfg, "flushMemory", "false");
        set_cli_value(&mut cfg, "engine", "podman");

        assert!(should_skip_flush(&cfg));
        assert_eq!(configured_engine(&cfg), "podman");
        assert_eq!(format_cli_value(&cfg, "flushMemory"), "false");
        assert_eq!(format_cli_value(&cfg, "engine"), "podman");
        assert_eq!(format_cli_value(&cfg, "missing"), "(not set)");
    }

    #[test]
    fn test_configured_engine_defaults_to_docker() {
        let mut cfg = AppConfig::new();
        set_cli_value(&mut cfg, "engine", "invalid");
        assert_eq!(configured_engine(&cfg), "docker");
        assert!(!should_skip_flush(&cfg));
    }
}
