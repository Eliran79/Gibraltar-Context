use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    #[serde(default = "default_context_limit")]
    pub context_limit: u64,

    #[serde(default = "default_critical_threshold")]
    pub critical_threshold: f64,

    #[serde(default = "default_warning_threshold")]
    pub warning_threshold: f64,

    /// Heuristic compression ratio for estimating total context from billable tokens
    /// Default: 0.071 (messages are ~7% of billable tokens)
    #[serde(default = "default_heuristic_ratio")]
    pub heuristic_ratio: f64,

    /// System overhead in tokens (prompts + tools + autocompact buffer)
    /// Default: 60,000 tokens
    #[serde(default = "default_system_overhead")]
    pub system_overhead: u64,
}

fn default_context_limit() -> u64 {
    200_000
}

fn default_critical_threshold() -> f64 {
    0.75
}

fn default_warning_threshold() -> f64 {
    0.60
}

fn default_heuristic_ratio() -> f64 {
    0.071
}

fn default_system_overhead() -> u64 {
    60_000
}

impl Default for Config {
    fn default() -> Self {
        Self {
            context_limit: default_context_limit(),
            critical_threshold: default_critical_threshold(),
            warning_threshold: default_warning_threshold(),
            heuristic_ratio: default_heuristic_ratio(),
            system_overhead: default_system_overhead(),
        }
    }
}

impl Config {
    /// Load config from file, checking project folder first, then home folder
    pub fn load() -> Result<Self> {
        // Try project-specific config first: ./.claude/gibraltar-context.toml
        let project_config = PathBuf::from(".claude").join("gibraltar-context.toml");
        if project_config.exists() {
            return Self::load_from_path(&project_config);
        }

        // Try global config: ~/.claude/gibraltar-context.toml
        if let Ok(home_config) = Self::home_config_path() {
            if home_config.exists() {
                return Self::load_from_path(&home_config);
            }
        }

        // No config found, use defaults
        eprintln!("Info: No config file found, using defaults");
        Ok(Self::default())
    }

    fn load_from_path(path: &PathBuf) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {:?}", path))?;

        let config: Config = toml::from_str(&contents)
            .with_context(|| format!("Failed to parse config file: {:?}", path))?;

        // Validate thresholds
        if config.warning_threshold >= config.critical_threshold {
            eprintln!("Warning: warning_threshold ({}) should be < critical_threshold ({})",
                     config.warning_threshold, config.critical_threshold);
        }

        eprintln!("Info: Loaded config from {:?}", path);
        Ok(config)
    }

    /// Get global config file path: ~/.claude/gibraltar-context.toml
    fn home_config_path() -> Result<PathBuf> {
        let home = std::env::var("HOME")
            .context("HOME environment variable not set")?;
        Ok(PathBuf::from(home).join(".claude").join("gibraltar-context.toml"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.context_limit, 200_000);
        assert_eq!(config.critical_threshold, 0.75);
        assert_eq!(config.warning_threshold, 0.60);
        assert_eq!(config.heuristic_ratio, 0.071);
        assert_eq!(config.system_overhead, 60_000);
    }
}
