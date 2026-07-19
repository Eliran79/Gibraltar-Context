#!/bin/bash
set -e

echo "🔨 Building Gibraltar-Context..."
cargo build --release

echo "📦 Installing hook binary..."
mkdir -p ~/.claude/hooks
cp target/release/gibraltar-context ~/.claude/hooks/gibraltar-context
chmod +x ~/.claude/hooks/gibraltar-context

echo "📦 Installing SessionStart hooks..."
cp hooks/sessionstart-context ~/.claude/hooks/gibraltar-context-sessionstart-context
cp hooks/sessionstart-continuation ~/.claude/hooks/gibraltar-context-sessionstart-continuation
chmod +x ~/.claude/hooks/gibraltar-context-sessionstart-context
chmod +x ~/.claude/hooks/gibraltar-context-sessionstart-continuation

echo "✅ Gibraltar-Context installed successfully!"
echo ""
echo "📝 To enable globally, add to ~/.claude/settings.json:"
echo '{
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
}'
echo ""
echo "📝 To enable for this project only, the configuration is already in .claude/settings.json"
echo ""
echo "🧪 Test the hooks:"
echo "# UserPromptSubmit hook:"
echo 'echo '"'"'{"session_id":"test","transcript_path":"/tmp/test.jsonl","hook_event_name":"UserPromptSubmit"}'"'"' | ~/.claude/hooks/gibraltar-context'
echo ""
echo "# SessionStart hooks:"
echo 'echo '"'"'{"session_id":"test","source":"startup"}'"'"' | ~/.claude/hooks/gibraltar-context-sessionstart-context'
echo 'echo '"'"'{"session_id":"test","source":"startup"}'"'"' | ~/.claude/hooks/gibraltar-context-sessionstart-continuation'
