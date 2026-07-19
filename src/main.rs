mod config;
mod context_parser;
mod hook_types;
mod jsonl_parser;
mod session_analyzer;
mod session_handoff;
mod threshold_checker;

use anyhow::{Context, Result};
use hook_types::HookInput;
use std::io;

fn main() -> Result<()> {
    // Load configuration
    let config = config::Config::load().unwrap_or_default();

    // Read hook input from stdin (provided by Claude Code)
    let input: HookInput = serde_json::from_reader(io::stdin())
        .context("Failed to parse hook input from stdin")?;

    // Calculate billable tokens for CURRENT SESSION ONLY (after last /clear)
    // This ensures we don't count tokens from previous cleared sessions
    let session_analysis = session_analyzer::calculate_current_session_tokens(&input.transcript_path)
        .unwrap_or_else(|_| session_analyzer::CurrentSessionAnalysis {
            session_start: session_analyzer::SessionBoundary {
                line_number: 0,
                event_type: "session_start".to_string(),
            },
            billable_tokens: 0,
            clear_detected: false,
        });

    let billable_tokens = session_analysis.billable_tokens;

    // Try to get EXACT context data from /context command output (Method A)
    // If available, use real system overhead and compression ratio
    let total_context = match context_parser::parse_context_from_jsonl(&input.transcript_path)? {
        Some(context_data) => {
            // Method A: Use exact /context data
            // This is the most accurate - matches exactly what /context shows!
            context_data.total_tokens
        }
        None => {
            // Method B: Fallback to heuristic estimation
            // total_context ≈ (billable_tokens × ratio) + system_overhead
            // Note: Less accurate, but works when user hasn't run /context yet
            jsonl_parser::estimate_total_context(
                billable_tokens,
                config.heuristic_ratio,
                config.system_overhead,
            )
        }
    };

    // Check usage against thresholds and generate response
    let output = threshold_checker::check_usage(total_context, &config);

    // Output hook response to stdout (consumed by Claude Code)
    println!("{}", serde_json::to_string(&output)?);

    Ok(())
}
