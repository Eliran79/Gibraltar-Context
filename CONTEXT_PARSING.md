# Context Usage Parsing from JSONL Files

## Overview

Claude Code's `/context` command shows the **total** context window usage, including:
- System prompt (2.9k)
- System tools (11.8k)
- Memory files (72)
- Messages (actual conversation)
- Autocompact buffer (45k)

**Total context = All of the above combined**

This is different from just counting tokens in the JSONL file, which only includes message tokens.

## The Problem

Gibraltar-Context was originally designed to count tokens from the JSONL transcript file using the `usage` field in each message. However, this **only counts message tokens**, not the full context window usage.

### Example:
- JSONL token count: ~44k tokens (messages only)
- `/context` shows: **104k tokens (52%)** <- This is the real usage!

## The Solution

We created `parse_context.sh` to extract the actual context usage from `/context` output that users paste into their session.

## How It Works

### 1. User Runs `/context`

The `/context` command output looks like this:

```
Context Usage
⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛀ ⛁ ⛁   claude-sonnet-4-5-20250929 · 104k/200k tokens (52%)
⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁ ⛁
...
```

### 2. User Pastes Output into Session

The output gets stored in the JSONL file within `<local-command-stdout>` tags.

### 3. Script Parses the Output

`parse_context.sh` does:
1. Finds the most recent `/context` output in the JSONL file
2. Handles `/clear` commands (only looks after the last `/clear`)
3. Extracts the token usage (e.g., "104k/200k tokens (52%)")
4. Returns the current usage in tokens (e.g., 104000)

## Usage

```bash
# Basic usage
./parse_context.sh <session-file.jsonl>

# Example with current session
./parse_context.sh ~/.claude/projects/-data-git-Gibraltar-ai-Gibraltar-Context/e16ee888-9b11-4955-b17a-afd80de65744.jsonl
# Output: 104000

# Example with no /context output
./parse_context.sh some-session.jsonl
# Output: Warning: No /context output found in some-session.jsonl
#         0
```

## Testing

Run the comprehensive test:

```bash
./test_parse_context.sh
```

Output:
```
=== Testing parse_context.sh on Gibraltar-Context Sessions ===

1. Current Session (e16ee888-9b11-4955-b17a-afd80de65744):
   Result: 104000

2. Test2 Session (8d141fb0-4c5c-4446-8a51-1e751af46aa8):
   Result: 62000
   /context outputs found:
     2025-10-06T06:23:12.044Z: 60k/200k tokens (30%)
     2025-10-06T06:23:59.681Z: 62k/200k tokens (31%)
```

## Handling /clear Commands

When a user runs `/clear`, the context is reset. The script handles this by:

1. Finding the timestamp of the most recent `/clear` command
2. Only considering `/context` outputs **after** that timestamp
3. If no `/clear` is found, uses the most recent `/context` from the entire session

### Example with /clear:

```
Time 10:00 - /context shows 50k tokens
Time 10:30 - User runs /clear
Time 11:00 - /context shows 20k tokens  <- Script returns this one
```

## Multiple /context Outputs

If a user pastes multiple `/context` outputs (e.g., tracking progress), the script always returns the **most recent** one.

### Example:

```
/context at 30%: 60k tokens
/context at 31%: 62k tokens  <- Script returns this one
```

## Integration with Gibraltar-Context

To integrate this into Gibraltar-Context's Rust code, we have two options:

### Option 1: Shell Script Integration (Current)
Call `parse_context.sh` from Rust using `std::process::Command`.

### Option 2: Native Rust Implementation
Rewrite the parsing logic in Rust for better performance and portability.

## Limitations

1. **Requires user to paste `/context` output** - The script can't generate context usage automatically; users must run `/context` and paste the output into the session.

2. **Accuracy depends on recency** - If the user hasn't pasted `/context` recently, the count may be outdated.

3. **No auto-detection** - We can't automatically run `/context` from a hook (hooks can't execute slash commands).

## Best Practices

1. **Paste `/context` regularly** during long sessions
2. **Paste `/context` after major operations** (large file reads, etc.)
3. **Always paste `/context` after `/clear`** to track the new session
4. **Update threshold configs** based on total context usage, not just message tokens

## Next Steps

- [ ] Integrate `parse_context.sh` into Gibraltar-Context hook
- [ ] Update threshold checker to use total context usage
- [ ] Add documentation for users about pasting `/context` output
- [ ] Consider fallback to JSONL token counting when no `/context` is available
