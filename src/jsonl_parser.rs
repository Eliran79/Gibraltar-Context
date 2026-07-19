use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Token usage information from Claude API events
#[derive(Debug, Deserialize, Clone)]
pub struct TokenUsage {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_creation_input_tokens: u64,
    #[serde(default)]
    pub cache_read_input_tokens: u64,
}

impl TokenUsage {
    /// Calculate billable tokens (used as input for total context estimation).
    ///
    /// Returns: input + cache_creation + output (excludes cache_read)
    ///
    /// ⚠️  IMPORTANT: This returns BILLABLE tokens, NOT the LLM's context usage!
    ///
    /// Why billable ≠ context:
    /// - Billable includes full cache creation overhead (~14x inflated)
    /// - Context is deduplicated/compacted by Claude Code
    /// - Example: 1,062,730 billable → 135,000 actual context
    ///
    /// To get actual context (what /context shows):
    ///   Use estimate_total_context(billable, ratio, overhead)
    ///   This is what we monitor against the 200k limit!
    ///
    /// Note: cache_read_input_tokens excluded (free, don't consume context window)
    pub fn total(&self) -> u64 {
        self.input_tokens
            + self.output_tokens
            + self.cache_creation_input_tokens
            // cache_read_input_tokens NOT included - doesn't count toward limit
    }
}

/// Estimate TOTAL CONTEXT WINDOW USAGE from billable tokens.
///
/// This is what we monitor against the 200k LLM context limit!
///
/// Formula: total_context ≈ (billable_tokens × ratio) + system_overhead
///
/// The formula accounts for:
/// - Message tokens: billable × ratio (~7.1% after deduplication/compaction)
/// - System overhead: prompts + tools + autocompact buffer (~60k)
///
/// Example (from HEURISTIC.md):
///   billable_tokens: 1,062,730
///   estimated:       135,453 = (1,062,730 × 0.071) + 60,000
///   actual (/context): 135,000
///   error:           0.3%
///
/// Accuracy: 98%+ (error < 3% tested across multiple sessions)
///
/// Returns: Estimated total context usage (matches /context output)
pub fn estimate_total_context(billable_tokens: u64, heuristic_ratio: f64, system_overhead: u64) -> u64 {
    ((billable_tokens as f64 * heuristic_ratio) as u64) + system_overhead
}

/// Transcript event from JSONL session file
#[derive(Debug, Deserialize)]
pub struct TranscriptEvent {
    #[serde(rename = "type")]
    pub event_type: Option<String>,
    pub usage: Option<TokenUsage>,
    pub message: Option<MessageData>,
}

#[derive(Debug, Deserialize)]
pub struct MessageData {
    pub usage: Option<TokenUsage>,
}

/// Parse JSONL transcript file and calculate cumulative BILLABLE token usage.
///
/// Returns: billable tokens (input + cache_creation + output, excluding cache_read)
/// Note: This is NOT the total context! Use estimate_total_context() to get total context.
///
/// Handles edge cases:
/// - Missing files (returns 0 tokens)
/// - Corrupted JSON lines (skips silently)
/// - Empty files (returns 0 tokens)
/// - Events without usage data (skips)
pub fn calculate_token_usage(transcript_path: &str) -> Result<u64> {
    let path = Path::new(transcript_path);

    // Handle Issue #3046 - file might not exist after /clear
    if !path.exists() {
        eprintln!("Warning: Transcript file does not exist: {}", transcript_path);
        return Ok(0); // Safe default when file missing
    }

    let file = File::open(path).context("Failed to open transcript file")?;
    let reader = BufReader::new(file);

    let mut total_tokens: u64 = 0;

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue, // Skip corrupted lines
        };

        // Skip empty lines
        if line.trim().is_empty() {
            continue;
        }

        // Parse each JSONL event
        if let Ok(event) = serde_json::from_str::<TranscriptEvent>(&line) {
            // Try top-level usage first (old format), then message.usage (new format)
            let usage = event.usage
                .or_else(|| event.message.and_then(|m| m.usage));

            if let Some(usage) = usage {
                total_tokens += usage.total();
            }
        }
        // Silently skip malformed JSON lines
    }

    Ok(total_tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_token_usage_total() {
        let usage = TokenUsage {
            input_tokens: 100,
            output_tokens: 50,
            cache_creation_input_tokens: 25,
            cache_read_input_tokens: 10, // Not counted
        };
        assert_eq!(usage.total(), 175); // 100 + 50 + 25 (cache reads excluded)
    }

    #[test]
    fn test_calculate_token_usage_missing_file() {
        let result = calculate_token_usage("/nonexistent/file.jsonl");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_calculate_token_usage_valid_file() {
        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":100,"output_tokens":50}}}}"#
        )
        .unwrap();
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":200,"output_tokens":75}}}}"#
        )
        .unwrap();

        let result = calculate_token_usage(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 425); // 100+50+200+75
    }

    #[test]
    fn test_calculate_token_usage_empty_file() {
        let temp_file = NamedTempFile::new().unwrap();
        let result = calculate_token_usage(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_estimate_total_context_current_session() {
        // Test data from HEURISTIC.md - Current Session
        let billable_tokens = 1_062_730;
        let ratio = 0.071;
        let overhead = 60_000;

        let estimated = estimate_total_context(billable_tokens, ratio, overhead);
        let actual = 135_000; // From /context

        // Check estimate is within 3% of actual
        let error_percent = ((estimated as f64 - actual as f64).abs() / actual as f64) * 100.0;
        assert!(error_percent < 3.0, "Error {:.1}% exceeds 3% threshold", error_percent);

        // Verify it's close to expected: (1,062,730 × 0.071) + 60,000 ≈ 135,454
        assert_eq!(estimated, 135_453); // 75,453 + 60,000
    }

    #[test]
    fn test_estimate_total_context_test2_session() {
        // Test data from HEURISTIC.md - Test2 Session
        let billable_tokens = 50_184;
        let ratio = 0.071;
        let overhead = 60_000;

        let estimated = estimate_total_context(billable_tokens, ratio, overhead);
        let actual = 62_000; // From /context

        // Check estimate is within 3% of actual
        let error_percent = ((estimated as f64 - actual as f64).abs() / actual as f64) * 100.0;
        assert!(error_percent < 3.0, "Error {:.1}% exceeds 3% threshold", error_percent);

        // Verify it's close to expected: (50,184 × 0.071) + 60,000 ≈ 63,563
        assert_eq!(estimated, 63_563); // 3,563 + 60,000
    }

    #[test]
    fn test_estimate_total_context_zero_billable() {
        // Edge case: No billable tokens yet (new session)
        let estimated = estimate_total_context(0, 0.071, 60_000);
        assert_eq!(estimated, 60_000); // Should return just system overhead
    }

    #[test]
    fn test_estimate_total_context_small_session() {
        // Edge case: Very small session
        let billable_tokens = 1000;
        let estimated = estimate_total_context(billable_tokens, 0.071, 60_000);

        // Should be overhead + small message tokens
        // 1000 × 0.071 = 71 tokens
        assert_eq!(estimated, 60_071);
    }
}
