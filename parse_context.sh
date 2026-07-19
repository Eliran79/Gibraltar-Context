#!/bin/bash
# Parse /context output from Claude Code JSONL session files
#
# Usage: ./parse_context.sh <session-file.jsonl>
#
# This script:
# 1. Finds the MOST RECENT /context output in the JSONL file
# 2. Handles /clear commands (resets context tracking)
# 3. Extracts the total token usage (e.g., "60k/200k tokens (30%)")
# 4. Returns the current usage in tokens

set -e

JSONL_FILE="${1:-}"

if [ -z "$JSONL_FILE" ]; then
    echo "Usage: $0 <session-file.jsonl>" >&2
    exit 1
fi

if [ ! -f "$JSONL_FILE" ]; then
    echo "Error: File not found: $JSONL_FILE" >&2
    exit 1
fi

# Find the most recent /clear command timestamp (if any)
LAST_CLEAR_TIMESTAMP=$(cat "$JSONL_FILE" | \
    jq -r 'select(.message.content | type == "string") |
           select(.message.content | contains("/clear")) |
           .timestamp' | \
    tail -1)

# Find the most recent /context output AFTER the last /clear (if any)
# The pattern we're looking for is: "60k/200k tokens (30%)"
if [ -n "$LAST_CLEAR_TIMESTAMP" ] && [ "$LAST_CLEAR_TIMESTAMP" != "null" ]; then
    # Filter for /context outputs AFTER the /clear command
    MOST_RECENT_CONTEXT=$(cat "$JSONL_FILE" | \
        jq -r --arg clear_ts "$LAST_CLEAR_TIMESTAMP" \
        'select(.message.content | type == "string") |
         select(.message.content | contains("Context Usage")) |
         select(.timestamp > $clear_ts) |
         {timestamp: .timestamp, content: .message.content}' | \
        jq -s 'sort_by(.timestamp) | .[-1].content' 2>/dev/null)
else
    # No /clear command, get the most recent /context
    MOST_RECENT_CONTEXT=$(cat "$JSONL_FILE" | \
        jq -r 'select(.message.content | type == "string") |
               select(.message.content | contains("Context Usage")) |
               {timestamp: .timestamp, content: .message.content}' | \
        jq -s 'sort_by(.timestamp) | .[-1].content' 2>/dev/null)
fi

if [ -z "$MOST_RECENT_CONTEXT" ] || [ "$MOST_RECENT_CONTEXT" = "null" ]; then
    echo "Warning: No /context output found in $JSONL_FILE" >&2
    echo "0"
    exit 0
fi

# Extract the token usage line: "60k/200k tokens (30%)"
# Use grep and sed to parse it
TOKEN_USAGE=$(echo "$MOST_RECENT_CONTEXT" | \
    grep -oP '\d+k/\d+k tokens \(\d+%\)' | \
    head -1)

if [ -z "$TOKEN_USAGE" ]; then
    echo "Warning: Could not parse token usage from /context output" >&2
    echo "0"
    exit 0
fi

# Extract the current usage (e.g., "60k" from "60k/200k tokens (30%)")
CURRENT_TOKENS=$(echo "$TOKEN_USAGE" | grep -oP '^\d+k' | sed 's/k$//')

# Convert to actual number (60k -> 60000)
CURRENT_TOKENS_NUM=$((CURRENT_TOKENS * 1000))

echo "$CURRENT_TOKENS_NUM"
