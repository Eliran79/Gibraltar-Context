use anyhow::Result;
use regex::Regex;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Parsed /context output values
#[derive(Debug, Clone, PartialEq)]
pub struct ContextData {
    /// Total context usage in tokens (e.g., 60k, 84k)
    pub total_tokens: u64,
    /// System prompt tokens
    pub system_prompt: u64,
    /// System tools tokens
    pub system_tools: u64,
    /// Memory files tokens
    pub memory_files: u64,
    /// Messages tokens (this is what varies!)
    pub messages: u64,
    /// Autocompact buffer tokens (reserved space)
    pub autocompact_buffer: u64,
}

impl ContextData {
    /// Calculate the percentage of context used
    pub fn percentage(&self) -> f64 {
        (self.total_tokens as f64 / 200_000.0) * 100.0
    }

    /// Check if this is close to the autocompact threshold
    pub fn near_autocompact(&self) -> bool {
        let active = self.total_tokens - self.autocompact_buffer;
        let threshold = 200_000 - self.autocompact_buffer;
        active as f64 / threshold as f64 > 0.8
    }

    /// Calculate the total system overhead (everything except messages and buffer)
    ///
    /// System overhead = System prompt + System tools + Memory files
    ///
    /// This overhead varies by:
    /// - Model (different models have different system prompts)
    /// - Project (different memory files, custom slash commands)
    /// - Machine (different .claude/CLAUDE.md files)
    /// - Time (system prompt updates, new tools added)
    pub fn system_overhead(&self) -> u64 {
        self.system_prompt + self.system_tools + self.memory_files
    }

    /// Calculate the compression ratio (messages / billable_tokens)
    ///
    /// This ratio tells us how billable tokens compress into context messages.
    /// Varies by session age due to prompt caching.
    pub fn compression_ratio(&self, billable_tokens: u64) -> f64 {
        if billable_tokens == 0 {
            return 0.0;
        }
        self.messages as f64 / billable_tokens as f64
    }

    /// Estimate total context if we only know billable tokens
    ///
    /// Formula: total_context ≈ system_overhead + (billable × compression_ratio) + buffer
    ///
    /// This is Method B (fallback when no /context available)
    pub fn estimate_total_from_billable(&self, billable_tokens: u64) -> u64 {
        let overhead = self.system_overhead();
        let messages_estimate = (billable_tokens as f64 * self.compression_ratio(billable_tokens)) as u64;
        overhead + messages_estimate + self.autocompact_buffer
    }
}

/// Parse /context output from JSONL transcript file.
///
/// Scans the JSONL file for `/context` command outputs and extracts
/// the token usage information.
///
/// Returns the MOST RECENT /context data found (if any).
///
/// Format expected:
/// ```
/// Context Usage
/// ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛀ ⛀ ⛶   claude-sonnet-4-5-20250929 · 60k/200k tokens (30%)
/// ...
/// ⛁ System prompt: 2.9k tokens (1.4%)
/// ⛁ System tools: 11.8k tokens (5.9%)
/// ⛁ Memory files: 72 tokens (0.0%)
/// ⛁ Messages: 181 tokens (0.1%)
/// ⛝ Autocompact buffer: 45.0k tokens (22.5%)
/// ```
pub fn parse_context_from_jsonl(transcript_path: &str) -> Result<Option<ContextData>> {
    let path = Path::new(transcript_path);

    if !path.exists() {
        return Ok(None);
    }

    let file = File::open(path)?;
    let reader = BufReader::new(file);

    // Regex patterns for parsing /context output
    let total_re = Regex::new(r"(\d+)k/200k tokens")?;
    let system_prompt_re = Regex::new(r"System prompt:\s*([\d.]+)k tokens")?;
    let system_tools_re = Regex::new(r"System tools:\s*([\d.]+)k tokens")?;
    let memory_files_re = Regex::new(r"Memory files:\s*(\d+) tokens")?;
    // Messages can be "181 tokens" or "0.181k tokens"
    let messages_k_re = Regex::new(r"Messages:\s*([\d.]+)k tokens")?;
    let messages_plain_re = Regex::new(r"Messages:\s*(\d+) tokens")?;
    let autocompact_re = Regex::new(r"Autocompact buffer:\s*([\d.]+)k tokens")?;

    let mut last_context: Option<ContextData> = None;
    let mut current_block = String::new();
    let mut in_context_block = false;

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };

        // Detect start of /context output
        if line.contains("Context Usage") || line.contains("⛁") || line.contains("⛶") || line.contains("⛝") {
            // If we were already in a context block, try to parse it first
            if in_context_block && current_block.contains("Autocompact buffer") {
                if let Some(context) = parse_context_block(&current_block, &total_re, &system_prompt_re, &system_tools_re, &memory_files_re, &messages_k_re, &messages_plain_re, &autocompact_re) {
                    last_context = Some(context);
                }
                current_block.clear();
            }
            in_context_block = true;
            current_block.push_str(&line);
            current_block.push('\n');
            continue;
        }

        if in_context_block {
            current_block.push_str(&line);
            current_block.push('\n');

            // Try to parse when we have enough data
            if current_block.contains("Autocompact buffer") {
                if let Some(context) = parse_context_block(&current_block, &total_re, &system_prompt_re, &system_tools_re, &memory_files_re, &messages_k_re, &messages_plain_re, &autocompact_re) {
                    last_context = Some(context);
                }
                // Reset for next block
                current_block.clear();
                in_context_block = false;
            }
        }
    }

    // Handle case where the last block was never closed (e.g., single-line JSONL entry)
    if in_context_block && current_block.contains("Autocompact buffer") {
        if let Some(context) = parse_context_block(&current_block, &total_re, &system_prompt_re, &system_tools_re, &memory_files_re, &messages_k_re, &messages_plain_re, &autocompact_re) {
            last_context = Some(context);
        }
    }

    Ok(last_context)
}

/// Parse a single /context output block
fn parse_context_block(
    block: &str,
    total_re: &Regex,
    system_prompt_re: &Regex,
    system_tools_re: &Regex,
    memory_files_re: &Regex,
    messages_k_re: &Regex,
    messages_plain_re: &Regex,
    autocompact_re: &Regex,
) -> Option<ContextData> {
    // Extract values from regex captures
    let total = total_re.captures(block)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u64>().ok())
        .map(|k| k * 1000)?;

    let system_prompt = system_prompt_re.captures(block)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .map(|k| (k * 1000.0) as u64)?;

    let system_tools = system_tools_re.captures(block)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .map(|k| (k * 1000.0) as u64)?;

    let memory_files = memory_files_re.captures(block)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u64>().ok())?;

    // Try both formats for messages: "k tokens" or plain "tokens"
    let messages = if let Some(cap) = messages_k_re.captures(block) {
        cap.get(1)
            .and_then(|m| m.as_str().parse::<f64>().ok())
            .map(|k| (k * 1000.0) as u64)
    } else {
        messages_plain_re.captures(block)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<u64>().ok())
    }?;

    let autocompact_buffer = autocompact_re.captures(block)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .map(|k| (k * 1000.0) as u64)?;

    Some(ContextData {
        total_tokens: total,
        system_prompt,
        system_tools,
        memory_files,
        messages,
        autocompact_buffer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_parse_context_minimal_session() {
        let mut temp_file = NamedTempFile::new().unwrap();

        // Simulate /context output in JSONL (as it appears in tool_result)
        let context_output = r#"{"type":"user","message":{"content":"Context Usage\n⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛀ ⛀ ⛶   claude-sonnet-4-5-20250929 · 60k/200k tokens (30%)\n\n⛁ System prompt: 2.9k tokens (1.4%)\n⛁ System tools: 11.8k tokens (5.9%)\n⛁ Memory files: 72 tokens (0.0%)\n⛁ Messages: 0.181k tokens (0.1%)\n⛝ Autocompact buffer: 45.0k tokens (22.5%)"}}"#;

        writeln!(temp_file, "{}", context_output).unwrap();

        let result = parse_context_from_jsonl(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());

        let context = result.unwrap();
        assert!(context.is_some());

        let data = context.unwrap();
        assert_eq!(data.total_tokens, 60_000);
        assert_eq!(data.system_prompt, 2_900);
        assert_eq!(data.system_tools, 11_800);
        assert_eq!(data.memory_files, 72);
        assert_eq!(data.messages, 181); // 0.181k = 181
        assert_eq!(data.autocompact_buffer, 45_000);
    }

    #[test]
    fn test_parse_context_larger_session() {
        let mut temp_file = NamedTempFile::new().unwrap();

        let context_output = r#"{"type":"user","message":{"content":"Context Usage\n⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛀ ⛁ ⛁   claude-sonnet-4-5-20250929 · 84k/200k tokens (42%)\n\n⛁ System prompt: 2.9k tokens (1.4%)\n⛁ System tools: 11.8k tokens (5.9%)\n⛁ Memory files: 72 tokens (0.0%)\n⛁ Messages: 24.4k tokens (12.2%)\n⛝ Autocompact buffer: 45.0k tokens (22.5%)"}}"#;

        writeln!(temp_file, "{}", context_output).unwrap();

        let result = parse_context_from_jsonl(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());

        let context = result.unwrap();
        assert!(context.is_some());

        let data = context.unwrap();
        assert_eq!(data.total_tokens, 84_000);
        assert_eq!(data.messages, 24_400);
    }

    #[test]
    fn test_parse_context_multiple_contexts_returns_last() {
        let mut temp_file = NamedTempFile::new().unwrap();

        // First /context
        writeln!(temp_file, r#"{{"message":{{"content":"Context Usage\n60k/200k tokens\nSystem prompt: 2.9k tokens\nSystem tools: 11.8k tokens\nMemory files: 72 tokens\nMessages: 10.0k tokens\nAutocompact buffer: 45.0k tokens"}}}}"#).unwrap();

        // Second /context (should be returned)
        writeln!(temp_file, r#"{{"message":{{"content":"Context Usage\n84k/200k tokens\nSystem prompt: 2.9k tokens\nSystem tools: 11.8k tokens\nMemory files: 72 tokens\nMessages: 24.4k tokens\nAutocompact buffer: 45.0k tokens"}}}}"#).unwrap();

        let result = parse_context_from_jsonl(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());

        let context = result.unwrap();
        assert!(context.is_some());

        let data = context.unwrap();
        assert_eq!(data.total_tokens, 84_000); // Should be from second /context
        assert_eq!(data.messages, 24_400);
    }

    #[test]
    fn test_parse_context_no_context_in_file() {
        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, r#"{{"type":"assistant","content":"Hello"}}"#).unwrap();

        let result = parse_context_from_jsonl(temp_file.path().to_str().unwrap());
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_context_data_percentage() {
        let data = ContextData {
            total_tokens: 60_000,
            system_prompt: 2_900,
            system_tools: 11_800,
            memory_files: 72,
            messages: 181,
            autocompact_buffer: 45_000,
        };

        assert_eq!(data.percentage(), 30.0); // 60k/200k = 30%
    }

    #[test]
    fn test_context_data_near_autocompact() {
        let data = ContextData {
            total_tokens: 170_000, // 170k total
            system_prompt: 2_900,
            system_tools: 11_800,
            memory_files: 72,
            messages: 110_228, // 170k - 45k - 14.8k
            autocompact_buffer: 45_000,
        };

        // Active: 170k - 45k = 125k
        // Threshold: 200k - 45k = 155k
        // Ratio: 125/155 = 0.806 > 0.8
        assert!(data.near_autocompact());
    }
}
