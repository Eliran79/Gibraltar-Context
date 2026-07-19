use anyhow::{Context, Result};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use crate::jsonl_parser::TranscriptEvent;

/// Represents a session boundary (either start of file or /clear command)
#[derive(Debug, Clone)]
pub struct SessionBoundary {
    /// Line number where this session starts (0-indexed)
    pub line_number: usize,
    /// Event type: "clear" or "session_start"
    pub event_type: String,
}

/// Result of analyzing the current session
#[derive(Debug)]
pub struct CurrentSessionAnalysis {
    /// Where the current session started
    pub session_start: SessionBoundary,
    /// Total billable tokens in current session only
    pub billable_tokens: u64,
    /// Whether any /clear commands were found in the file
    pub clear_detected: bool,
}

/// Find the last /clear command in the JSONL transcript.
///
/// Scans the entire file and returns the line number of the LAST /clear event.
/// If no /clear found, returns None (meaning entire file is one session).
///
/// Detection logic:
/// - Looks for events with type="message_start" (new format)
/// - Checks if message content contains "/clear" command
/// - Returns the LAST occurrence (most recent /clear)
///
/// Note: /clear creates a new session, resetting the context window.
fn find_last_clear_event(transcript_path: &str) -> Result<Option<usize>> {
    let path = Path::new(transcript_path);

    if !path.exists() {
        return Ok(None);
    }

    let file = File::open(path).context("Failed to open transcript file")?;
    let reader = BufReader::new(file);

    let mut last_clear_line: Option<usize> = None;

    for (line_num, line) in reader.lines().enumerate() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };

        if line.trim().is_empty() {
            continue;
        }

        // Try to detect /clear command
        // The /clear command appears in various event types, but we look for
        // message content containing the command
        if line.contains("/clear") || line.contains("\"clear\"") {
            // TODO: Improve detection - parse JSON properly to check message.content
            // For now, use simple string matching as fallback
            last_clear_line = Some(line_num);
        }
    }

    Ok(last_clear_line)
}

/// Calculate billable tokens for the CURRENT SESSION ONLY.
///
/// This is the key function for accurate context estimation!
///
/// Process:
/// 1. Find the last /clear event (if any)
/// 2. Count tokens only from that point forward
/// 3. Return cumulative billable tokens for current session
///
/// Handles:
/// - No /clear: counts from start of file (entire session)
/// - One or more /clear: counts from LAST /clear only
/// - Missing file: returns 0 tokens
///
/// Returns: billable tokens (input + cache_creation + output) for current session
pub fn calculate_current_session_tokens(transcript_path: &str) -> Result<CurrentSessionAnalysis> {
    let path = Path::new(transcript_path);

    // Handle missing file
    if !path.exists() {
        eprintln!("Warning: Transcript file does not exist: {}", transcript_path);
        return Ok(CurrentSessionAnalysis {
            session_start: SessionBoundary {
                line_number: 0,
                event_type: "session_start".to_string(),
            },
            billable_tokens: 0,
            clear_detected: false,
        });
    }

    // Find last /clear event
    let last_clear_line = find_last_clear_event(transcript_path)?;

    let session_start = match last_clear_line {
        Some(line_num) => SessionBoundary {
            line_number: line_num,
            event_type: "clear".to_string(),
        },
        None => SessionBoundary {
            line_number: 0,
            event_type: "session_start".to_string(),
        },
    };

    // Now count tokens from session_start onwards
    let file = File::open(path).context("Failed to open transcript file")?;
    let reader = BufReader::new(file);

    let mut total_tokens: u64 = 0;
    let start_line = session_start.line_number;

    for (line_num, line) in reader.lines().enumerate() {
        // Skip lines before current session start
        if line_num < start_line {
            continue;
        }

        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };

        if line.trim().is_empty() {
            continue;
        }

        // Parse and accumulate tokens
        if let Ok(event) = serde_json::from_str::<TranscriptEvent>(&line) {
            let usage = event.usage
                .or_else(|| event.message.and_then(|m| m.usage));

            if let Some(usage) = usage {
                total_tokens += usage.total();
            }
        }
    }

    Ok(CurrentSessionAnalysis {
        session_start,
        billable_tokens: total_tokens,
        clear_detected: last_clear_line.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_no_clear_command() {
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

        let result = calculate_current_session_tokens(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());

        let analysis = result.unwrap();
        assert_eq!(analysis.billable_tokens, 425); // 100+50+200+75
        assert!(!analysis.clear_detected);
        assert_eq!(analysis.session_start.event_type, "session_start");
        assert_eq!(analysis.session_start.line_number, 0);
    }

    #[test]
    fn test_with_clear_command() {
        let mut temp_file = NamedTempFile::new().unwrap();

        // Session 1 (before /clear) - should be ignored
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":100,"output_tokens":50}}}}"#
        )
        .unwrap();

        // /clear command (line 1)
        writeln!(
            temp_file,
            r#"{{"type":"message","content":"/clear"}}"#
        )
        .unwrap();

        // Session 2 (after /clear) - should be counted
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":200,"output_tokens":75}}}}"#
        )
        .unwrap();
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":300,"output_tokens":100}}}}"#
        )
        .unwrap();

        let result = calculate_current_session_tokens(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());

        let analysis = result.unwrap();

        // Should only count tokens after /clear (200+75+300+100 = 675)
        assert_eq!(analysis.billable_tokens, 675);
        assert!(analysis.clear_detected);
        assert_eq!(analysis.session_start.event_type, "clear");
        assert_eq!(analysis.session_start.line_number, 1); // /clear at line 1
    }

    #[test]
    fn test_multiple_clear_commands() {
        let mut temp_file = NamedTempFile::new().unwrap();

        // Session 1
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":100,"output_tokens":50}}}}"#
        )
        .unwrap();

        // First /clear (line 1)
        writeln!(
            temp_file,
            r#"{{"type":"message","content":"/clear"}}"#
        )
        .unwrap();

        // Session 2
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":200,"output_tokens":75}}}}"#
        )
        .unwrap();

        // Second /clear (line 3) - THIS IS THE CURRENT SESSION START
        writeln!(
            temp_file,
            r#"{{"type":"message","content":"/clear"}}"#
        )
        .unwrap();

        // Session 3 (current)
        writeln!(
            temp_file,
            r#"{{"type":"assistant","usage":{{"input_tokens":300,"output_tokens":100}}}}"#
        )
        .unwrap();

        let result = calculate_current_session_tokens(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());

        let analysis = result.unwrap();

        // Should only count tokens after LAST /clear (300+100 = 400)
        assert_eq!(analysis.billable_tokens, 400);
        assert!(analysis.clear_detected);
        assert_eq!(analysis.session_start.line_number, 3); // Last /clear at line 3
    }

    #[test]
    fn test_missing_file() {
        let result = calculate_current_session_tokens("/nonexistent/file.jsonl");
        assert!(result.is_ok());

        let analysis = result.unwrap();
        assert_eq!(analysis.billable_tokens, 0);
        assert!(!analysis.clear_detected);
    }

    #[test]
    fn test_empty_file() {
        let temp_file = NamedTempFile::new().unwrap();
        let result = calculate_current_session_tokens(temp_file.path().to_str().unwrap());

        assert!(result.is_ok());
        let analysis = result.unwrap();
        assert_eq!(analysis.billable_tokens, 0);
        assert!(!analysis.clear_detected);
    }
}
