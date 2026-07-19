# SessionStart Hook - Automatic Session Continuation

## Executive Summary

We successfully implemented and tested automatic session continuation using Claude Code's `SessionStart` hook. This eliminates the need for manual copy/paste of continuation context between sessions.

## Problem Statement

Gibraltar-Context detects when context usage reaches critical levels and instructs Claude to create a `CONTINUE_SESSION.md` file. However, the user must then:
1. Manually start a new Claude Code session
2. Manually provide the continuation context (copy/paste or file reference)

This creates friction in the handoff process.

## Solution: SessionStart Hook

Claude Code provides a `SessionStart` hook that triggers when a new session starts, with matchers for:
- `startup` - New session
- `resume` - Resume from `--resume`, `--continue`, or `/resume`
- `clear` - After `/clear` command
- `compact` - After compact operation

The hook can inject context automatically using JSON output:

```json
{
  "hookSpecificOutput": {
    "hookEventName": "SessionStart",
    "additionalContext": "content here"
  }
}
```

## Implementation

### Hook Script

Created `/tmp/session-start-hook.py`:

```python
#!/usr/bin/env python3
import json
import sys
import os
from pathlib import Path

def main():
    hook_input = json.load(sys.stdin)
    project_dir = os.environ.get('CLAUDE_PROJECT_DIR', os.getcwd())
    continuation_file = Path(project_dir) / "CONTINUE_SESSION.md"

    if continuation_file.exists():
        additional_context = continuation_file.read_text()
        output = {
            "hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": f"""
🔄 **Auto-loaded continuation context from previous session**

{additional_context}

---
*Loaded by SessionStart hook on {hook_input.get("source", "unknown")}*
"""
            }
        }
        print(json.dumps(output, indent=2))

    sys.exit(0)
```

### Configuration

Added to `.claude/settings.json`:

```json
{
  "hooks": {
    "SessionStart": [
      {
        "hooks": [{
          "type": "command",
          "command": "/tmp/session-start-hook.py"
        }]
      }
    ]
  }
}
```

## Testing Results

### Test 1: Auto-load Continuation Context (2025-10-07)

**Setup:**
1. Created test continuation file: `CONTINUE_SESSION.md`
2. Configured SessionStart hook in project settings
3. Started new Claude Code session

**Results:**
✅ Hook triggered successfully on session startup
✅ Continuation context automatically loaded
✅ New Claude instance received context without user intervention
✅ Context displayed in `<session-start-hook>` section

**Verification:**
```
<session-start-hook>
🔄 **Auto-loaded continuation context from previous session**

# Test Continuation Context
[... full content loaded ...]

---
*Loaded by SessionStart hook on startup*
</session-start-hook>
```

### Test 2: Trigger /context Command (2025-10-07)

**Setup:**
1. Created simple bash hook: `/tmp/sessionstart-context.sh`
2. Hook injects: "Please run `/context` now to show the current token usage."
3. Started new Claude Code session

**Results:**
✅ Hook triggered successfully
⚠️ Claude attempted to run `/context` as a SlashCommand tool (failed)
✅ User manually ran `/context` and it worked
✅ Shows precise token usage: 60k/200k (30%)

**Observation:**
- `/context` is a built-in CLI command, not accessible programmatically from hooks
- Claude interprets the instruction but cannot execute `/context` itself
- User must manually run the command
- **Alternative approach needed**: Hook should instruct user to run `/context`, not try to run it directly

### Manual Hook Test

```bash
# Command
export CLAUDE_PROJECT_DIR=/data/git/Gibraltar/Gibraltar-Context
echo '{"session_id":"test","transcript_path":"/tmp/test.jsonl","hook_event_name":"SessionStart","source":"startup"}' \
  | /tmp/session-start-hook.py

# Result
{
  "hookSpecificOutput": {
    "hookEventName": "SessionStart",
    "additionalContext": "... [continuation content] ..."
  }
}
```

## Integration with Gibraltar-Context

### Current Flow (Manual)
1. Gibraltar-Context detects critical threshold (75%)
2. Injects mandatory instructions via `UserPromptSubmit` hook
3. Claude creates `CONTINUE_SESSION.md`
4. User manually starts new session: `claude code`
5. User manually provides continuation context

### Proposed Flow (Automatic)
1. Gibraltar-Context detects critical threshold (75%)
2. Injects mandatory instructions via `UserPromptSubmit` hook
3. Claude creates `CONTINUE_SESSION.md`
4. User starts new session: `claude code`
5. **SessionStart hook automatically loads continuation context** ✨
6. New session continues seamlessly

### Implementation Steps

1. **Add SessionStart hook generation to install script**
   - Create `~/.claude/hooks/gibraltar-context-session-start`
   - Make executable
   - Add to global settings if desired

2. **Update project template**
   - Include SessionStart hook in `.claude/settings.json` template
   - Document in README

3. **Optional: Auto-spawn capability**
   - Create spawn script: `~/.claude/hooks/spawn-claude-session`
   - Detect terminal emulator (tmux, screen, gnome-terminal, etc.)
   - Launch new session automatically
   - Add config option: `auto_spawn_session = true/false`

4. **Update critical threshold message**
   ```rust
   writeln!(
       &mut instructions,
       "To continue in a new session with auto-loaded context:"
   ).unwrap();
   writeln!(
       &mut instructions,
       "1. Run: claude code"
   ).unwrap();
   writeln!(
       &mut instructions,
       "2. SessionStart hook will automatically load this context"
   ).unwrap();
   ```

## Benefits

✅ **Zero friction** - No manual copy/paste required
✅ **Seamless handoff** - Context loads automatically
✅ **User-friendly** - Single command to continue: `claude code`
✅ **Reliable** - File-based state transfer
✅ **Non-intrusive** - Only activates when continuation file exists
✅ **Transparent** - User sees what context was loaded

## Limitations

⚠️ **Settings reload required** - Hook changes need session restart to take effect
⚠️ **File-based** - Relies on filesystem for continuation state
⚠️ **Security** - Users must trust the hook script (standard Claude Code security model)
⚠️ **Terminal spawning** - Auto-spawn requires terminal emulator detection (optional feature)
⚠️ **Cannot run /context programmatically** - `/context` is a CLI command, not accessible from hooks
  - Hook can only suggest user to run `/context`
  - Precise token tracking must be done via JSONL parsing (existing Gibraltar-Context approach)

## Security Considerations

1. **Hook script validation**
   - Script only reads files, doesn't execute arbitrary code
   - Uses safe file operations (no shell injection)
   - Validates JSON input

2. **Claude Code security model**
   - Hooks captured at session startup
   - Changes require user review via `/hooks` menu
   - Users prompted to trust project on first run

3. **Best practices**
   - Store hook scripts in trusted locations
   - Use absolute paths in configuration
   - Review hook behavior before deploying

## Files Created (Temporary - For Testing)

- `/tmp/session-start-hook.py` - SessionStart hook implementation
- `/tmp/launch-new-claude.sh` - Session spawn script
- `/tmp/spawn-new-session.sh` - Alternative spawn script
- `/tmp/CONTINUE_SESSION_TEST.md` - Test continuation context
- `/tmp/AUTO_CONTINUATION_DEMO.md` - Demo documentation

## Files Modified (Project)

- `.claude/settings.json` - Added SessionStart hook configuration
- `CONTINUE_SESSION.md` - Test continuation file (should be in .gitignore)

## Next Steps

1. ✅ **Proof of concept complete** - SessionStart hook works
2. 🔲 **Integrate into Gibraltar-Context** - Add hook generation to install script
3. 🔲 **Production deployment** - Move hook script to permanent location
4. 🔲 **Documentation** - Update README and user guide
5. 🔲 **Optional: Auto-spawn** - Implement automatic session spawning
6. 🔲 **Testing** - Verify with real critical threshold scenarios

## References

- [Claude Code Hooks Documentation](https://docs.claude.com/en/docs/claude-code/hooks)
- [SessionStart Hook Specification](https://docs.claude.com/en/docs/claude-code/hooks#sessionstart)
- Gibraltar-Context project: `/data/git/Gibraltar/Gibraltar-Context`

## Conclusion

The SessionStart hook successfully enables automatic session continuation. This feature significantly improves the user experience when context limits are reached, eliminating manual steps and creating a seamless handoff between sessions.

The implementation is simple, reliable, and follows Claude Code's security model. Integration into Gibraltar-Context would be straightforward and highly beneficial for users.

---

**Status**: ✅ Proof of concept validated
**Date**: 2025-10-07
**Tested by**: Claude Code session 46adbe3a-998e-42e4-bd05-133c6ba9d4e9
