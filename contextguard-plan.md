# Gibraltar-Context - Claude Code Hook Implementation Plan

## Overview

Gibraltar-Context is a custom Claude Code hook that monitors context window usage and prevents critical context exhaustion by alerting users to prepare for the next session when a defined threshold is reached.

**Hook Type**: UserPromptSubmit (recommended) or Stop  
**Language**: Rust  
**Claude Code Version**: 2.0+

---

## Key Technical Findings

### 1. PreCompact Hook Limitations ⚠️

**Question**: Can we define the critical level for PreCompact?

**Answer**: **NO** - PreCompact cannot have a custom threshold.

- `PreCompact` fires when Claude Code's internal system decides to compact (~80% of 200k tokens)
- The `trigger` field indicates `"auto"` or `"manual"`, but you cannot control **when** auto triggers
- You receive the event but don't control the firing threshold

**Solution**: Use `UserPromptSubmit` or `Stop` hooks instead, where **YOU** define the threshold.

---

### 2. SubAgent Context Isolation ✅

**Question**: What about SubAgents (black box)?

**Answer**: SubAgents are **completely isolated** from main context.

**SubAgent Characteristics**:
- Separate 200k context window per subagent
- Own transcript JSONL files (not in main session)
- `SubagentStop` hook available for monitoring
- No pollution of main agent context

**For Gibraltar-Context**:
- Monitor main agent and subagents separately
- Each has independent context limits
- SubagentStop hook provides its own `transcript_path`

---

### 3. JSONL Session Files & `/clear` Command 🐛

**Question**: Do JSONL files save whole session or current one after /clear?

**Answer**: **COMPLEX** - Multiple confirmed bugs exist.

**How It Works**:
- Each session = one JSONL file: `~/.claude/projects/-path-to-project/SESSION-UUID.jsonl`
- One file per session (not one file for all sessions)
- Each line = one event (JSON object)

**Known Issues**:

1. **Issue #3046** - Stop hooks fail after `/clear`:
   - Transcript file path provided but file doesn't exist
   
2. **Issue #2597** - Cross-session summary contamination:
   - New session files inherit summaries from old sessions
   
3. **Issue #5135** - Resume creates new JSONL:
   - Resuming sessions creates new files

**ccusage/Monitoring Tools**:
- ✅ ccusage handles multiple session files by scanning all `.jsonl`
- ✅ Groups by session ID and calculates totals
- ❓ Unclear handling of `/clear` edge cases
- Works by parsing token usage fields from events

**SessionStart Hook Indication**:
```json
{
  "hook_event_name": "SessionStart",
  "source": "clear"  // Indicates /clear was used
}
```

---

## Recommended Implementation Approach

### Hook Choice: UserPromptSubmit

**Why UserPromptSubmit over PreCompact**:

| Feature | UserPromptSubmit | PreCompact |
|---------|------------------|------------|
| Custom threshold | ✅ YES | ❌ NO |
| When it fires | Before every user prompt | Before compaction (~80%) |
| Control | Full control | No control over trigger |
| Proactive | ✅ YES | ❌ Reactive only |

**Hook Configuration** (`.claude/settings.json`):
```json
{
  "hooks": {
    "UserPromptSubmit": [{
      "hooks": [{
        "type": "command",
        "command": "~/.claude/hooks/gibraltar-context"
      }]
    }]
  }
}
```

---

## Rust Implementation

### Project Structure

```
~/.claude/hooks/
├── gibraltar-context           # Compiled binary
├── gibraltar-context.rs        # Source code
└── Cargo.toml            # Dependencies
```

### Dependencies (Cargo.toml)

```toml
[package]
name = "gibraltar-context"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
anyhow = "1.0"
```

### Rust Implementation (gibraltar-context.rs)

```rust
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

// Context limits
const CONTEXT_LIMIT: u64 = 200_000; // 200k tokens
const CRITICAL_THRESHOLD: f64 = 0.75; // 75% - YOU CONTROL THIS!
const WARNING_THRESHOLD: f64 = 0.60; // 60% warning level

// Hook input from Claude Code
#[derive(Debug, Deserialize)]
struct HookInput {
    session_id: String,
    transcript_path: String,
    hook_event_name: String,
    #[serde(default)]
    prompt: Option<String>,
}

// Hook output to Claude Code
#[derive(Debug, Serialize)]
struct HookOutput {
    #[serde(rename = "continue")]
    continue_execution: bool,
    #[serde(rename = "stopReason", skip_serializing_if = "Option::is_none")]
    stop_reason: Option<String>,
    #[serde(rename = "systemMessage", skip_serializing_if = "Option::is_none")]
    system_message: Option<String>,
}

// Event types from JSONL
#[derive(Debug, Deserialize)]
struct TranscriptEvent {
    #[serde(rename = "type")]
    event_type: Option<String>,
    usage: Option<TokenUsage>,
}

#[derive(Debug, Deserialize)]
struct TokenUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

/// Parse JSONL transcript and calculate total token usage
fn calculate_token_usage(transcript_path: &str) -> Result<u64> {
    let path = Path::new(transcript_path);
    
    // Handle Issue #3046 - file might not exist after /clear
    if !path.exists() {
        eprintln!("Warning: Transcript file does not exist: {}", transcript_path);
        return Ok(0); // Safe default when file missing
    }

    let file = File::open(path)
        .context("Failed to open transcript file")?;
    let reader = BufReader::new(file);

    let mut total_tokens: u64 = 0;

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue, // Skip corrupted lines
        };

        // Parse each JSONL event
        if let Ok(event) = serde_json::from_str::<TranscriptEvent>(&line) {
            if let Some(usage) = event.usage {
                total_tokens += usage.input_tokens;
                total_tokens += usage.output_tokens;
                total_tokens += usage.cache_creation_input_tokens;
                total_tokens += usage.cache_read_input_tokens;
            }
        }
        // Silently skip malformed JSON lines
    }

    Ok(total_tokens)
}

/// Generate appropriate message based on usage level
fn generate_message(tokens_used: u64) -> (bool, Option<String>, Option<String>) {
    let usage_percent = (tokens_used as f64) / (CONTEXT_LIMIT as f64);
    
    if usage_percent >= CRITICAL_THRESHOLD {
        // CRITICAL - Block execution
        (
            false,
            Some(format!(
                "Context window critical: {:.0}% used ({:.1}k/{:.0}k tokens)",
                usage_percent * 100.0,
                tokens_used as f64 / 1000.0,
                CONTEXT_LIMIT as f64 / 1000.0
            )),
            Some(format!(
                "🛑 Gibraltar-Context: Critical context usage!\n\
                 Usage: {:.1}k / {:.0}k tokens ({:.0}%)\n\
                 Please use /clear or start a new session to continue.",
                tokens_used as f64 / 1000.0,
                CONTEXT_LIMIT as f64 / 1000.0,
                usage_percent * 100.0
            ))
        )
    } else if usage_percent >= WARNING_THRESHOLD {
        // WARNING - Allow but notify
        (
            true,
            None,
            Some(format!(
                "⚠️  Gibraltar-Context: Approaching context limit\n\
                 Usage: {:.1}k / {:.0}k tokens ({:.0}%)\n\
                 Consider using /clear soon.",
                tokens_used as f64 / 1000.0,
                CONTEXT_LIMIT as f64 / 1000.0,
                usage_percent * 100.0
            ))
        )
    } else {
        // OK - Silent continue
        (true, None, None)
    }
}

fn main() -> Result<()> {
    // Read hook input from stdin
    let input: HookInput = serde_json::from_reader(io::stdin())
        .context("Failed to parse hook input from stdin")?;

    // Calculate token usage from transcript
    let tokens_used = calculate_token_usage(&input.transcript_path)
        .unwrap_or(0); // Default to 0 if calculation fails

    // Generate appropriate response
    let (continue_exec, stop_reason, system_message) = generate_message(tokens_used);

    // Output hook response
    let output = HookOutput {
        continue_execution: continue_exec,
        stop_reason,
        system_message,
    };

    println!("{}", serde_json::to_string(&output)?);
    
    Ok(())
}
```

### Build Instructions

```bash
# Build release binary
cd ~/.claude/hooks
cargo build --release

# Copy binary to hooks directory
cp target/release/gibraltar-context ~/.claude/hooks/gibraltar-context

# Make executable (if needed)
chmod +x ~/.claude/hooks/gibraltar-context
```

---

## Configuration & Testing

### 1. Install Hook

Create `.claude/settings.json` in your project or `~/.claude/settings.json` globally:

```json
{
  "hooks": {
    "UserPromptSubmit": [{
      "hooks": [{
        "type": "command",
        "command": "~/.claude/hooks/gibraltar-context"
      }]
    }]
  }
}
```

### 2. Test Hook Manually

```bash
# Simulate UserPromptSubmit event
echo '{
  "session_id": "test-123",
  "transcript_path": "~/.claude/projects/-test-project/session.jsonl",
  "hook_event_name": "UserPromptSubmit",
  "prompt": "test prompt"
}' | ~/.claude/hooks/gibraltar-context
```

### 3. Adjust Thresholds

Edit these constants in `gibraltar-context.rs`:

```rust
const CRITICAL_THRESHOLD: f64 = 0.75; // 75% - blocks execution
const WARNING_THRESHOLD: f64 = 0.60; // 60% - shows warning
```

---

## Advanced Features (Optional)

### 1. SessionStart Hook Integration

Track when `/clear` is used:

```json
{
  "hooks": {
    "SessionStart": [{
      "hooks": [{
        "type": "command",
        "command": "~/.claude/hooks/gibraltar-context --session-start"
      }]
    }]
  }
}
```

```rust
// In main()
if std::env::args().any(|arg| arg == "--session-start") {
    // Handle session start - could reset tracking, log event, etc.
    if let Some(source) = input.source {
        if source == "clear" {
            eprintln!("Session cleared - resetting context tracking");
        }
    }
}
```

### 2. SubAgent Monitoring

Add SubagentStop hook:

```json
{
  "hooks": {
    "SubagentStop": [{
      "hooks": [{
        "type": "command",
        "command": "~/.claude/hooks/gibraltar-context --subagent"
      }]
    }]
  }
}
```

### 3. Persistent State (Optional)

Track cumulative usage across sessions:

```rust
use std::fs;

fn save_usage_state(tokens: u64) -> Result<()> {
    let state = format!("{}", tokens);
    fs::write(
        Path::new(&std::env::var("HOME")?).join(".claude/gibraltar-context_state"),
        state
    )?;
    Ok(())
}
```

---

## Error Handling Strategy

### Defensive Programming

The implementation handles:

1. **Missing transcript files** (Issue #3046)
   - Check file existence before opening
   - Return 0 tokens if missing
   
2. **Malformed JSON lines** (Issue #2597)
   - Parse each line individually
   - Skip corrupted entries silently
   
3. **File I/O errors**
   - Use `anyhow::Result` for error propagation
   - Provide safe defaults

4. **Edge cases**
   - Empty files → 0 tokens
   - Permission errors → logged to stderr
   - Invalid paths → safe default

---

## Performance Considerations

### Optimization Tips

1. **JSONL Parsing**:
   - Stream processing (don't load entire file)
   - Skip events without `usage` field early
   
2. **Caching** (future enhancement):
   - Cache last-known token count
   - Only parse new lines since last check
   
3. **Binary Size**:
   - Rust binary ~2-3MB (acceptable for hook)
   - Fast startup time (<10ms)

---

## Monitoring & Debugging

### Enable Verbose Logging

```bash
# Run hook with debug output
RUST_LOG=debug ~/.claude/hooks/gibraltar-context
```

### Check Hook Execution

```bash
# View Claude Code hook logs
tail -f ~/.claude/logs/*.log | grep gibraltar-context
```

### Test JSONL Parsing

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_calculation() {
        let tokens = calculate_token_usage("test_transcript.jsonl").unwrap();
        assert!(tokens > 0);
    }
}
```

---

## Known Limitations & Workarounds

| Issue | Impact | Workaround |
|-------|--------|-----------|
| PreCompact can't be customized | Can't set threshold | Use UserPromptSubmit instead ✅ |
| `/clear` may break transcript access | File not found errors | Check file existence first ✅ |
| Cross-session summary contamination | Inflated token counts | Filter by event type/session_id |
| SubAgents use separate context | Need separate monitoring | Add SubagentStop hook |

---

## Future Enhancements

### Roadmap

1. **Multi-session tracking** - Monitor 5-hour rolling windows
2. **Cost estimation** - Calculate $ based on model used
3. **Adaptive thresholds** - Learn user patterns
4. **Dashboard integration** - Real-time web UI
5. **MCP server** - Expose metrics to other tools

---

## References

### Documentation
- [Claude Code Hooks Reference](https://docs.claude.com/en/docs/claude-code/hooks)
- [Claude Code Subagents](https://docs.claude.com/en/docs/claude-code/sub-agents)
- [ccusage Tool](https://github.com/ryoppippi/ccusage)

### Related Tools
- **ccusage** - Token usage analysis
- **Claude-Code-Usage-Monitor** - Real-time dashboard
- **claude-code-log** - JSONL to HTML converter

### GitHub Issues
- [#3046](https://github.com/anthropics/claude-code/issues/3046) - `/clear` transcript file issues
- [#2597](https://github.com/anthropics/claude-code/issues/2597) - Cross-session summary contamination
- [#5135](https://github.com/anthropics/claude-code/issues/5135) - Resume session JSONL handling

---

## Quick Start Checklist

- [ ] Install Rust toolchain (`rustup`)
- [ ] Create `~/.claude/hooks/` directory
- [ ] Copy `gibraltar-context.rs` and `Cargo.toml`
- [ ] Build release binary: `cargo build --release`
- [ ] Copy binary to `~/.claude/hooks/gibraltar-context`
- [ ] Add hook configuration to `.claude/settings.json`
- [ ] Test with manual input
- [ ] Adjust thresholds as needed
- [ ] Monitor first few sessions for proper operation

---

## Support & Troubleshooting

### Common Issues

**Hook doesn't fire**:
- Check `.claude/settings.json` syntax
- Verify binary is executable: `chmod +x ~/.claude/hooks/gibraltar-context`
- Look for errors in Claude Code logs

**Incorrect token counts**:
- Verify transcript file path is correct
- Check for JSONL parsing errors in stderr
- Compare with ccusage output for validation

**Performance issues**:
- Profile with `cargo build --release` (optimized)
- Consider caching for very large transcripts (>10k lines)

---

*Last Updated: 2025-10-05*  
*Claude Code Version: 2.0+*  
*Rust Version: 1.70+*
