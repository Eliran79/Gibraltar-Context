use crate::config::Config;
use crate::hook_types::HookOutput;
use crate::session_handoff;

/// Check token usage against thresholds and generate appropriate response
pub fn check_usage(tokens_used: u64, config: &Config) -> HookOutput {
    let usage_percent = (tokens_used as f64) / (config.context_limit as f64);

    if usage_percent >= config.critical_threshold {
        // CRITICAL - Generate session handoff instructions
        let message = session_handoff::generate_handoff_instructions(
            tokens_used,
            config.context_limit,
            usage_percent,
        );

        HookOutput::allow_with_warning(message)
    } else if usage_percent >= config.warning_threshold {
        // WARNING - Allow but notify
        let message = format!(
            "⚠️  Gibraltar-Context: Approaching context limit\n\
             Usage: {:.1}k / {:.0}k tokens ({:.0}%)\n\
             Consider using /clear soon.",
            tokens_used as f64 / 1000.0,
            config.context_limit as f64 / 1000.0,
            usage_percent * 100.0
        );

        HookOutput::allow_with_warning(message)
    } else {
        // OK - Silent continue
        HookOutput::allow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> Config {
        Config {
            context_limit: 200_000,
            critical_threshold: 0.75,
            warning_threshold: 0.60,
            heuristic_ratio: 0.071,
            system_overhead: 60_000,
        }
    }

    #[test]
    fn test_below_warning_threshold() {
        let config = default_config();
        let output = check_usage(100_000, &config); // 50%
        assert!(output.decision.is_none());
        assert!(output.hook_specific_output.additional_context.is_none());
    }

    #[test]
    fn test_warning_threshold() {
        let config = default_config();
        let output = check_usage(125_000, &config); // 62.5%
        assert!(output.decision.is_none());
        assert!(output.hook_specific_output.additional_context.is_some());
        assert!(output.hook_specific_output.additional_context.unwrap().contains("⚠️"));
    }

    #[test]
    fn test_critical_threshold() {
        let config = default_config();
        let output = check_usage(155_000, &config); // 77.5%
        assert!(output.decision.is_none()); // No longer blocking
        assert!(output.reason.is_none());
        assert!(output.hook_specific_output.additional_context.is_some());
        let context = output.hook_specific_output.additional_context.unwrap();
        assert!(context.contains("🚨"));
        assert!(context.contains("MANDATORY ACTION REQUIRED"));
    }

    #[test]
    fn test_exact_critical_threshold() {
        let config = default_config();
        let output = check_usage(150_000, &config); // Exactly 75%
        assert!(output.decision.is_none()); // No longer blocking
        assert!(output.hook_specific_output.additional_context.is_some());
    }
}
