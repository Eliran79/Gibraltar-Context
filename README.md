# Gibraltar-Context

**Claude Code Hook for Context Window Monitoring**

Gibraltar-Context is a Rust-based hook for Claude Code that monitors context window usage and prevents critical context exhaustion by alerting users before reaching token limits.

## 🎯 Features

- **Real-time token monitoring** - Tracks usage from Claude Code session JSONL files
- **Automatic session continuation** - SessionStart hooks for seamless context handoff
- **Configurable thresholds** - TOML config file (project or global)
- **Zero dependencies** - Fast, lightweight Rust binary (~433KB)
- **Defensive error handling** - Handles missing files, corrupted JSON, and edge cases
- **Non-intrusive** - Silent when usage is normal, alerts only when needed

## 📊 How It Works

Gibraltar-Context uses **two measurement methods** with **three hooks** for comprehensive context management:

### Method A: Exact `/context` Parsing (100% Accuracy)
When you run `/context`, Gibraltar-Context:
1. **Parses the output** from the JSONL transcript
2. **Extracts exact token counts** (system, tools, messages, buffer)
3. **Uses this as the baseline** for all monitoring
4. **Updates automatically** each time you run `/context`

### Method B: Heuristic Estimation (~98% Accuracy)
When no `/context` output is available, Gibraltar-Context:
1. **Counts billable tokens** from API usage events
2. **Applies compression ratio** (accounts for deduplication)
3. **Adds system overhead** (prompts, tools, buffer)
4. **Formula**: `total ≈ (billable × 0.071) + 60,000`

### UserPromptSubmit Hook (Token Monitoring)
1. **Before each prompt**, reads the session transcript JSONL file
2. **Tries Method A** (parse `/context` output) for exact accuracy
3. **Falls back to Method B** (heuristic) if no `/context` available
4. **Checks against thresholds**:
   - **< 60%**: Silent, allows continuation
   - **60-75%**: Shows warning message, allows continuation
   - **≥ 75%**: Creates `CONTINUE_SESSION.md` with handoff instructions

### SessionStart Hooks (Automatic Continuation)
1. **sessionstart-context**: Asks Claude to prompt user to run `/context` for accuracy
2. **sessionstart-continuation**: Auto-loads `CONTINUE_SESSION.md` if present
3. **Zero friction**: New sessions automatically continue with previous context

**💡 Pro Tip**: Run `/context` at the start of your session for 100% accurate monitoring!

## 🚀 Quick Start

### Installation

```bash
# Clone or navigate to Gibraltar-Context directory
cd /data/git/Gibraltar/Gibraltar-Context

# Build and install
./install.sh
```

### Enable Globally

Add to `~/.claude/settings.json`:

```json
{
  "hooks": {
    "SessionStart": [{
      "hooks": [
        {
          "type": "command",
          "command": "~/.claude/hooks/gibraltar-context-sessionstart-context"
        },
        {
          "type": "command",
          "command": "~/.claude/hooks/gibraltar-context-sessionstart-continuation"
        }
      ]
    }],
    "UserPromptSubmit": [{
      "hooks": [{
        "type": "command",
        "command": "~/.claude/hooks/gibraltar-context"
      }]
    }]
  }
}
```

### Enable Per-Project

The hook is already configured in [.claude/settings.json](.claude/settings.json) for this project.

## 🧪 Testing

```bash
# Test with missing file (should return safe default)
echo '{"session_id":"test","transcript_path":"/tmp/nonexistent.jsonl","hook_event_name":"UserPromptSubmit"}' | ~/.claude/hooks/gibraltar-context

# Expected output:
# {"continue":true}
# Warning: Transcript file does not exist: /tmp/nonexistent.jsonl
```

## ⚙️ Configuration

Gibraltar-Context looks for config files in this order:
1. `.claude/gibraltar-context.toml` (project-specific)
2. `~/.claude/gibraltar-context.toml` (global)
3. Built-in defaults (if no config found)

### Project-Specific Config

Create [.claude/gibraltar-context.toml](.claude/gibraltar-context.toml):

```toml
# Total context window limit (default: 200000)
context_limit = 200000

# Critical threshold - blocks execution (default: 0.75 = 75%)
critical_threshold = 0.75

# Warning threshold - shows warning (default: 0.60 = 60%)
warning_threshold = 0.60
```

### Testing Configuration

For testing, set low thresholds (new sessions start ~30%):

```toml
context_limit = 200000
critical_threshold = 0.40  # Block at 40%
warning_threshold = 0.35   # Warn at 35%
```

No rebuild needed - config is read at runtime!

## 📁 Project Structure

```
Gibraltar-Context/
├── src/
│   ├── main.rs              # Hook entry point
│   ├── config.rs            # TOML config loader
│   ├── hook_types.rs        # Claude Code hook I/O structures
│   ├── jsonl_parser.rs      # JSONL transcript parsing
│   ├── threshold_checker.rs # Token usage thresholds
│   └── session_handoff.rs   # Session continuation generation
├── hooks/
│   ├── sessionstart-context       # Prompts /context command
│   └── sessionstart-continuation  # Auto-loads CONTINUE_SESSION.md
├── .claude/
│   ├── gibraltar-context.toml    # Project config (test thresholds)
│   └── settings.json        # Hook registration
├── Cargo.toml               # Rust dependencies
├── install.sh               # Installation script
└── README.md                # This file
```

## 🔍 Implementation Details

### JSONL Parsing

Adapted from [HalluciGuard](../HalluciGuard/src/jsonl_processor.rs):

- Streams JSONL line-by-line (no memory overhead)
- Extracts token usage from each event
- Handles all token types: input, output, cache creation, cache read
- Defensive against missing files and corrupted lines

### Hook Integration

- **Input**: JSON from Claude Code via stdin
- **Output**: JSON response to stdout
- **Fields**:
  - `continue`: `true` (allow) or `false` (block)
  - `stopReason`: Optional blocking reason
  - `systemMessage`: Optional user-facing message

### Error Handling

Handles known Claude Code issues:

- **Issue #3046**: Missing transcript files after `/clear`
- **Issue #2597**: Cross-session summary contamination
- Safe defaults: missing file = 0 tokens

## 📈 Example Output

### Warning (60-75%)

```
⚠️  Gibraltar-Context: Approaching context limit
Usage: 125.0k / 200.0k tokens (63%)
Consider using /clear soon.
```

### Critical (≥75%)

```
🛑 Gibraltar-Context: Critical context usage!
Usage: 155.0k / 200.0k tokens (78%)
Please use /clear or start a new session to continue.
```

## 🛠️ Development

```bash
# Run tests
cargo test

# Build optimized release
cargo build --release

# Check binary size
ls -lh target/release/gibraltar-context

# Manual test with sample data
echo '{"session_id":"test","transcript_path":"test_data.jsonl","hook_event_name":"UserPromptSubmit"}' | cargo run --release
```

## 🔗 Related Projects

- **[HalluciGuard](../HalluciGuard/)** - Hallucination detection
- **[Gibraltar-Task](../Gibraltar-Task/)** - Task management
- **[ccusage](https://github.com/ryoppippi/ccusage)** - Token usage analysis

## 📚 References

- [Claude Code Hooks Documentation](https://docs.claude.com/en/docs/claude-code/hooks)
- [Implementation Plan](gibraltar-context-plan.md)
- [GitHub Issues](https://github.com/anthropics/claude-code/issues)

## 📝 License

Part of the Gibraltar toolkit.

---

**Built with Gibraltar-Task** - See [tasks/](tasks/) for implementation tracking
