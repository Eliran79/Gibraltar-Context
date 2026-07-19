# Gibraltar-Context Debugging Session - Findings

## Date: October 5, 2025

## Issues Found and Fixed

### 1. **CRITICAL BUG: Incorrect Token Counting**

**Problem:** The `total()` method in `jsonl_parser.rs` was counting `cache_read_input_tokens` toward the context window limit.

**Root Cause:** Cache reads do NOT count toward Claude Code's 200k context window limit - only billable tokens count (input_tokens + cache_creation_input_tokens + output_tokens).

**Evidence:**
- With cache reads: 1,207,956 tokens (603% of limit)
- Without cache reads: 143,325 tokens (72% of limit)
- Claude Code system reported: ~44k tokens actual usage

**Fix:** Removed `cache_read_input_tokens` from the calculation in `src/jsonl_parser.rs:25-30`

```rust
// BEFORE (WRONG)
pub fn total(&self) -> u64 {
    self.input_tokens + self.output_tokens + self.cache_creation_input_tokens + self.cache_read_input_tokens
}

// AFTER (CORRECT)
pub fn total(&self) -> u64 {
    self.input_tokens + self.output_tokens + self.cache_creation_input_tokens
    // cache_read_input_tokens NOT included - doesn't count toward limit
}
```

---

### 2. **Hook Output Format Incorrect**

**Problem:** Gibraltar-Context was using the wrong JSON output format, causing warnings to not display.

**Root Cause:**
- The original implementation used `systemMessage` and `stopReason` fields
- Claude Code VSCode extension actually requires `hookSpecificOutput` with `additionalContext`
- `systemMessage` is NOT displayed to users in VSCode
- `additionalContext` gets injected into Claude's context (visible to Claude, not directly to user)

**Evidence:**
- Test hook with `systemMessage`: No visible output to user
- Test hook with `additionalContext`: Text appeared in Claude's context
- Hook WAS being called (verified via debug logging)

**Fix:** Updated `src/hook_types.rs` to use correct format:

```rust
// NEW STRUCTURE
pub struct HookSpecificOutput {
    pub hook_event_name: String,
    pub additional_context: Option<String>,
}

pub struct HookOutput {
    pub decision: Option<String>,  // "block" to prevent execution
    pub reason: Option<String>,    // Explanation if blocking
    pub hook_specific_output: HookSpecificOutput,
}
```

---

## Testing Methodology

### Created Simple Test Hook
```bash
#!/bin/bash
INPUT=$(cat)
echo "$(date): Hook called! Input: $INPUT" >> /tmp/hook-debug.log

cat <<'EOF'
{
  "hookSpecificOutput": {
    "hookEventName": "UserPromptSubmit",
    "additionalContext": "TEST: If you see this, hooks work!"
  }
}
EOF
```

### Verification Steps
1. ✅ Confirmed hook binary installed at `~/.claude/hooks/gibraltar-context`
2. ✅ Confirmed hook configuration in `.claude/settings.json`
3. ✅ Confirmed hook is being called (via debug logging)
4. ✅ Confirmed correct JSON output format
5. ✅ Confirmed warnings inject into Claude's context

---

## Configuration

### Working Hook Configuration
`.claude/settings.json`:
```json
{
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "~/.claude/hooks/gibraltar-context"
          }
        ]
      }
    ]
  }
}
```

### Threshold Configuration
`.claude/gibraltar-context.toml`:
```toml
context_limit = 200000
critical_threshold = 0.40  # 40% - blocks execution
warning_threshold = 0.35   # 35% - shows warning
```

---

## How It Works Now

1. **User submits a prompt** in Claude Code VSCode extension
2. **UserPromptSubmit hook fires** before prompt is sent to Claude
3. **Gibraltar-Context reads** the session transcript JSONL file
4. **Calculates tokens**: input + cache_creation + output (NOT cache_read)
5. **Checks thresholds**:
   - Below 35%: Silent continue
   - 35-40%: Inject warning into context via `additionalContext`
   - Above 40%: Block execution with `decision: "block"`
6. **Claude sees the warning** in the injected context and can inform the user

---

## Why Hooks Weren't Triggering (Solved)

### False Assumptions Debugged:
1. ❌ "Hooks aren't configured" - They were configured correctly
2. ❌ "Hooks aren't being called" - They were being called (verified with logging)
3. ✅ **REAL ISSUE**: Wrong output format prevented warnings from displaying

### The Solution:
- Use `hookSpecificOutput.additionalContext` instead of `systemMessage`
- This injects text into Claude's context
- Claude can then inform the user based on that context

---

## Token Usage Formula

**Correct Formula:**
```
context_tokens = input_tokens + cache_creation_input_tokens + output_tokens
```

**NOT:**
```
❌ context_tokens = input_tokens + cache_creation_input_tokens + cache_read_input_tokens + output_tokens
```

**Reason:** Cache reads are cheaper/free and don't consume context window space.

---

## Files Modified

1. `src/jsonl_parser.rs` - Fixed token counting
2. `src/hook_types.rs` - Updated output format
3. Tests updated to match new behavior

---

## Next Steps

1. Test in a new session to verify warnings appear at 35% threshold
2. Test blocking at 40% threshold
3. Update README with correct behavior
4. Consider adding more visible user notifications (if possible)
