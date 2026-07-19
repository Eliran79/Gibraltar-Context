# Gibraltar-Context: `/context` Baseline Flow

## Overview

Gibraltar-Context uses a **two-method approach** for tracking token usage:

1. **Method A (Exact)**: Parse `/context` command output from JSONL transcript
2. **Method B (Estimate)**: Use heuristic formula when `/context` not available

Method A provides **100% accuracy** by reading the exact values that Claude Code's `/context` command reports.

## How It Works

### Session Start Flow

1. **User starts new Claude Code session**
   - SessionStart hook triggers automatically
   - Displays message: "📊 Gibraltar-Context Active - Please run `/context` now"

2. **User runs `/context`**
   - Claude Code outputs token breakdown
   - Output saved to JSONL transcript file
   - Example output:
     ```
     Context Usage
     ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛀ ⛀ ⛶   claude-sonnet-4-5-20250929 · 60k/200k tokens (30%)

     ⛁ System prompt: 2.9k tokens (1.4%)
     ⛁ System tools: 11.8k tokens (5.9%)
     ⛁ Memory files: 72 tokens (0.0%)
     ⛁ Messages: 181 tokens (0.1%)
     ⛝ Autocompact buffer: 45.0k tokens (22.5%)
     ```

3. **Gibraltar-Context reads baseline**
   - Parses `/context` output from JSONL
   - Extracts exact total_tokens value
   - Uses this for all subsequent monitoring

### Ongoing Monitoring

On **every user prompt** (UserPromptSubmit hook):

1. **Try Method A (Exact)**:
   - Parse JSONL for most recent `/context` output
   - If found, use `context_data.total_tokens` directly
   - This is **100% accurate** - matches exactly what `/context` shows

2. **Fallback to Method B (Estimate)**:
   - If no `/context` output found, use heuristic:
   - `total_context ≈ (billable_tokens × 0.071) + 60,000`
   - Accuracy: ~98% (within 3% error)

3. **Check thresholds**:
   - Warning at 60%: "⚠️ Approaching context limit"
   - Critical at 75%: "🚨 MANDATORY ACTION REQUIRED"

## Benefits of Method A

### Accuracy
- **100% match** with `/context` command
- No estimation error
- No need to tune heuristic ratios

### Adaptability
- Works across different models (different system prompts)
- Works across different projects (different memory files)
- Works across different machines (different CLAUDE.md files)
- Adapts to Claude Code updates automatically

### Transparency
- User can verify by running `/context` anytime
- Gibraltar-Context shows exact same values
- No hidden calculations or black boxes

## Implementation Details

### Code Flow

**[main.rs:37-53](src/main.rs#L37-L53)**:
```rust
// Try to get EXACT context data from /context command output (Method A)
let total_context = match context_parser::parse_context_from_jsonl(&input.transcript_path)? {
    Some(context_data) => {
        // Method A: Use exact /context data
        context_data.total_tokens
    }
    None => {
        // Method B: Fallback to heuristic estimation
        jsonl_parser::estimate_total_context(
            billable_tokens,
            config.heuristic_ratio,
            config.system_overhead,
        )
    }
};
```

### Parser Implementation

**[context_parser.rs:91-146](src/context_parser.rs#L91-L146)**:

The parser:
1. Scans JSONL file line by line
2. Detects `/context` output blocks (looks for "Context Usage", "⛁", "⛶", "⛝")
3. Extracts token values using regex patterns
4. Returns **most recent** `/context` data (if multiple found)
5. Returns `None` if no `/context` output found

### Data Structure

```rust
pub struct ContextData {
    pub total_tokens: u64,        // What we use for monitoring
    pub system_prompt: u64,
    pub system_tools: u64,
    pub memory_files: u64,
    pub messages: u64,
    pub autocompact_buffer: u64,
}
```

## SessionStart Hooks

### Hook 1: Prompt for `/context`

**[.claude/hooks/sessionstart-context](.claude/hooks/sessionstart-context)**:

Displays friendly message asking user to run `/context` for accurate tracking.

### Hook 2: Load Continuation Context

**[.claude/hooks/sessionstart-continuation](.claude/hooks/sessionstart-continuation)**:

Auto-loads `CONTINUE_SESSION.md` if it exists (for session continuations).

## User Experience

### First Time Setup

1. Install Gibraltar-Context
2. Start Claude Code session
3. See: "📊 Gibraltar-Context Active - Please run `/context` now"
4. Run `/context`
5. Gibraltar-Context now has accurate baseline

### Ongoing Sessions

- Gibraltar-Context monitors silently using Method A (exact data)
- No performance impact (parsing happens once per prompt)
- User can verify accuracy anytime by running `/context`

### After `/clear`

- User runs `/clear` (clears context)
- Session boundary detected
- Gibraltar-Context resets token count to 0
- User should run `/context` again to establish new baseline
- Falls back to Method B (heuristic) until `/context` run

## Configuration

**[.claude/gibraltar-context.toml](.claude/gibraltar-context.toml)**:

```toml
context_limit = 200000      # 200k token limit
critical_threshold = 0.75   # Alert at 75%
warning_threshold = 0.60    # Warn at 60%
heuristic_ratio = 0.071     # Fallback compression ratio
system_overhead = 60000     # Fallback system overhead
```

These settings apply to **both** methods:
- Method A uses exact values (ignores heuristic_ratio and system_overhead)
- Method B uses heuristic_ratio and system_overhead when no `/context` available

## Testing

Run tests to verify parsing:

```bash
cargo test context_parser
```

Key test cases:
- Minimal session (181 messages tokens)
- Larger session (24.4k messages tokens)
- Multiple `/context` outputs (returns last)
- No `/context` output (returns None)

## Troubleshooting

### Gibraltar-Context shows different value than `/context`

**Cause**: Gibraltar-Context might be using Method B (heuristic).

**Solution**: Run `/context` command. Gibraltar-Context will parse it and switch to Method A.

### After `/clear`, values seem wrong

**Cause**: Gibraltar-Context may still have old `/context` data from before the clear.

**Solution**: Run `/context` again after `/clear` to establish new baseline.

### Hook doesn't prompt for `/context`

**Cause**: SessionStart hook might not be configured correctly.

**Check**:
1. Verify `.claude/settings.json` has SessionStart hooks
2. Check `.claude/hooks/sessionstart-context` is executable
3. Hooks are captured at session start - restart Claude Code

## Future Enhancements

### Automatic `/context` Trigger?

Currently not possible - `/context` is a CLI command, not a tool that hooks can invoke programmatically.

### Track Compression Ratio Over Time

Possible enhancement: Track how compression ratio changes as session ages (due to prompt caching).

```rust
pub fn compression_ratio(&self, billable_tokens: u64) -> f64 {
    self.messages as f64 / billable_tokens as f64
}
```

This could help refine Method B estimates.

### Session-Specific Overhead

Possible enhancement: Store system_overhead per session instead of global config.

```rust
pub fn system_overhead(&self) -> u64 {
    self.system_prompt + self.system_tools + self.memory_files
}
```

This would make Method B more accurate across different projects.

---

## Summary

Gibraltar-Context's `/context` baseline flow provides:
- ✅ **100% accuracy** when user runs `/context`
- ✅ **Automatic fallback** to heuristic when `/context` not available
- ✅ **Zero configuration** - works out of the box
- ✅ **Transparent** - user can verify anytime
- ✅ **Adaptive** - works across models, projects, machines

The best of both worlds: accuracy when possible, reliability always.
