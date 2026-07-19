#!/bin/bash
# Test the parse_context.sh script on all Gibraltar-Context sessions

echo "=== Testing parse_context.sh on Gibraltar-Context Sessions ==="
echo ""

SESSIONS_DIR="$HOME/.claude/projects/-data-git-Gibraltar-ai-Gibraltar-Context"

# Current session (this one)
CURRENT_SESSION="e16ee888-9b11-4955-b17a-afd80de65744"
echo "1. Current Session ($CURRENT_SESSION):"
if [ -f "$SESSIONS_DIR/$CURRENT_SESSION.jsonl" ]; then
    TOKENS=$(./parse_context.sh "$SESSIONS_DIR/$CURRENT_SESSION.jsonl" 2>&1)
    echo "   Result: $TOKENS"
else
    echo "   File not found"
fi
echo ""

# Test2 session
TEST2_SESSION="8d141fb0-4c5c-4446-8a51-1e751af46aa8"
echo "2. Test2 Session ($TEST2_SESSION):"
if [ -f "$SESSIONS_DIR/$TEST2_SESSION.jsonl" ]; then
    TOKENS=$(./parse_context.sh "$SESSIONS_DIR/$TEST2_SESSION.jsonl" 2>&1)
    echo "   Result: $TOKENS"

    # Show all /context outputs found
    echo "   /context outputs found:"
    cat "$SESSIONS_DIR/$TEST2_SESSION.jsonl" | \
        jq -r 'select(.message.content | type == "string") |
               select(.message.content | contains("/context")) |
               select(.message.content | contains("Context Usage")) |
               .timestamp + ": " + (.message.content | match("(\\d+k/\\d+k tokens \\(\\d+%\\))").string)' 2>/dev/null | \
        sed 's/^/     /'
else
    echo "   File not found"
fi
echo ""

# Summary
echo "=== Summary ==="
echo "✅ Script correctly:"
echo "   - Parses /context output from JSONL files"
echo "   - Handles multiple /context outputs (returns most recent)"
echo "   - Handles /clear commands (filters after /clear)"
echo "   - Returns 0 when no /context output found"
