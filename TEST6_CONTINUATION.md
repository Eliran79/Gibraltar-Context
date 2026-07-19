# Test 6 Session - Heuristic Validation with /clear Detection

## Session Context

**Test 6 Session - Fresh Start (No /clear yet)**
```
Total context: 60k tokens (30%)
- System prompt: 2.9k
- System tools: 11.8k
- Memory files: 72
- Messages: 181 tokens ← Very minimal!
- Autocompact buffer: 45k (reserved)

Actual active context: 15k tokens (60k - 45k buffer)
```

## Objectives

1. **Validate /clear detection** - Verify session_analyzer correctly handles fresh sessions
2. **Test billable-to-context ratio** - Calculate accurate compression ratio for minimal session
3. **Validate system overhead** - Confirm 60k baseline is correct
4. **Document findings** - Update HEURISTIC.md with validated data

## Tasks for Claude

### 1. Find Test 6 Session JSONL Path

The session JSONL file should be in `~/.claude/projects/-data-git-Gibraltar-ai-Gibraltar-Context/`.

Find the most recent JSONL file (created in last 10 minutes).

### 2. Calculate Billable Tokens from Test 6

Use the new session analyzer:

```bash
# Build and run the session analyzer on Test 6 JSONL
cargo build --release
./target/release/gibraltar-context < test_input.json
```

Or create a standalone test:

```rust
use gibraltar-context::session_analyzer::calculate_current_session_tokens;

let analysis = calculate_current_session_tokens("/path/to/test6.jsonl")?;
println!("Billable tokens: {}", analysis.billable_tokens);
println!("Clear detected: {}", analysis.clear_detected);
println!("Session start line: {}", analysis.session_start.line_number);
```

### 3. Calculate and Validate Heuristic Ratio

**Known values from /context:**
- Total context: 60,000 tokens
- Messages: 181 tokens
- System overhead: 14,772 tokens (2.9k + 11.8k + 72)
- Autocompact buffer: 45,000 tokens

**Formula validation:**
```
actual_context = billable_tokens × ratio + system_overhead
60,000 = billable_tokens × ratio + 14,772

Therefore:
Messages portion = 60,000 - 14,772 - 45,000 = 181 tokens ✓

Required ratio = 181 / billable_tokens
```

### 4. Expected Results

**Fresh session characteristics:**
- ✅ `clear_detected = false` (no /clear in file)
- ✅ `session_start.line_number = 0` (starts from beginning)
- ✅ Small billable_tokens (minimal conversation)
- ✅ High ratio (more messages, less cache overhead)

### 5. Compare with Old Session (Before /clear detection)

Test the SAME session with the old `calculate_token_usage()` function to see if results differ.

**Expected:** Same results (no /clear in this session, so both methods should match)

### 6. Update Documentation

Once validated, update HEURISTIC.md with:
- Test 6 session data (60k context, 181 message tokens)
- Calculated billable tokens
- Actual compression ratio for minimal session
- Error percentage

## Success Criteria

✅ Session analyzer correctly identifies fresh session (no /clear)
✅ Billable tokens calculated from JSONL
✅ Compression ratio matches actual /context data (< 5% error)
✅ System overhead validated (14.8k ± system + 45k buffer = 60k baseline)
✅ Documentation updated in HEURISTIC.md

## Next Step: Test /clear Detection

After validating Test 6, run `/clear` in that session and:
1. Continue conversation (add a few messages)
2. Run `/context` again to get new totals
3. Verify session_analyzer only counts tokens AFTER the /clear
4. Confirm old session tokens are excluded

This will prove the /clear detection works correctly!

---

## Implementation Prompt for Claude

**Start here:**

```
I need you to validate the new /clear detection feature in Gibraltar-Context.

Context:
- Fresh session "Test 6" has 60k context (181 message tokens)
- JSONL file is at ~/.claude/projects/-data-git-Gibraltar-ai-Gibraltar-Context/
- New session_analyzer.rs module detects /clear boundaries

Tasks:
1. Find the Test 6 session JSONL file (most recent in last 10 min)
2. Use calculate_current_session_tokens() to analyze it
3. Calculate the compression ratio: 181 / billable_tokens
4. Validate against actual /context data (60k total)
5. Update HEURISTIC.md with Test 6 findings

Show me:
- Billable tokens from JSONL
- Calculated ratio
- Error percentage vs actual context
- Whether clear_detected flag is false (as expected)
```
