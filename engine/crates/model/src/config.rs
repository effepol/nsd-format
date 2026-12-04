//! Engine configuration (CONTRATTO.md §3.1).
//!
//! The defaults are `spec/recognition/config.default.json`, built into the
//! binary. A configuration given by the user is merged over them: objects
//! field by field, every other value replaced. Sections this milestone does
//! not know yet are kept as they are in `extra`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `spec/recognition/config.default.json`, as built into the binary.
pub const DEFAULT_CONFIG_JSON: &str =
    include_str!("../../../../spec/recognition/config.default.json");

/// The engine configuration. Only the `read` section is typed for now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u32,
    pub read: ReadConfig,
    /// The sections of later steps and any unknown field, kept as read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Section `read` (step 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadConfig {
    /// A run of at least this many consecutive `jump` records is a trim.
    pub trim_jumps: u32,
    /// Unknown fields, kept as read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A configuration that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// Not JSON, or not a JSON object.
    Syntax(String),
    /// JSON, but a field has the wrong type or an impossible value.
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Syntax(m) => write!(f, "configurazione non leggibile: {m}"),
            ConfigError::Invalid(m) => write!(f, "configurazione non valida: {m}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Reads a configuration and merges it over the defaults.
    pub fn from_json(text: &str) -> Result<Config, ConfigError> {
        let given: Value =
            serde_json::from_str(text).map_err(|e| ConfigError::Syntax(e.to_string()))?;
        if !given.is_object() {
            return Err(ConfigError::Syntax("non è un oggetto JSON".to_owned()));
        }
        let mut merged: Value =
            serde_json::from_str(DEFAULT_CONFIG_JSON).expect("config.default.json is valid JSON");
        merge(&mut merged, given);
        let cfg: Config =
            serde_json::from_value(merged).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        if cfg.read.trim_jumps == 0 {
            return Err(ConfigError::Invalid(
                "read.trimJumps deve essere almeno 1".to_owned(),
            ));
        }
        Ok(cfg)
    }
}

/// Merges `given` over `base`: objects field by field, other values replaced.
fn merge(base: &mut Value, given: Value) {
    match (base, given) {
        (Value::Object(base), Value::Object(given)) => {
            for (key, value) in given {
                match base.get_mut(&key) {
                    Some(slot) => merge(slot, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (slot, value) => *slot = value,
    }
}

impl Default for Config {
    /// The values of `config.default.json`.
    fn default() -> Self {
        Config::from_json("{}").expect("config.default.json is a valid configuration")
    }
}

impl Default for ReadConfig {
    fn default() -> Self {
        Config::default().read
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError};
    use serde_json::Value;

    #[test]
    fn defaults_are_the_file() {
        let cfg = Config::default();
        assert_eq!(cfg.version, 1);
        assert_eq!(cfg.read.trim_jumps, 3);
        assert!(cfg.read.extra.is_empty());
        // The sections of later steps are kept.
        assert_eq!(cfg.extra["segment"]["reversalAngle"], Value::from(150));
        assert_eq!(cfg.extra["write"]["palette"].as_array().unwrap().len(), 16);
    }

    /// M1.2: one value given, the rest from the defaults.
    #[test]
    fn m1_2_merge() {
        let cfg = Config::from_json("{\"read\":{\"trimJumps\":4}}").unwrap();
        assert_eq!(cfg.read.trim_jumps, 4);
        let default = Config::default();
        assert_eq!(cfg.version, default.version);
        assert_eq!(cfg.extra, default.extra);
    }

    #[test]
    fn merge_is_deep_and_keeps_unknown_fields() {
        let cfg =
            Config::from_json("{\"read\":{\"nuovo\":true},\"segment\":{\"tie\":{\"radius\":3}}}")
                .unwrap();
        assert_eq!(cfg.read.trim_jumps, 3);
        assert_eq!(cfg.read.extra["nuovo"], Value::Bool(true));
        assert_eq!(cfg.extra["segment"]["tie"]["radius"], Value::from(3));
        assert_eq!(cfg.extra["segment"]["tie"]["maxStitches"], Value::from(8));
    }

    #[test]
    fn errors() {
        assert!(matches!(
            Config::from_json("nope"),
            Err(ConfigError::Syntax(_))
        ));
        assert!(matches!(
            Config::from_json("[]"),
            Err(ConfigError::Syntax(_))
        ));
        assert!(matches!(
            Config::from_json("{\"read\":{\"trimJumps\":\"3\"}}"),
            Err(ConfigError::Invalid(_))
        ));
        assert!(matches!(
            Config::from_json("{\"read\":{\"trimJumps\":0}}"),
            Err(ConfigError::Invalid(_))
        ));
    }
}
