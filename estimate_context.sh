#!/bin/bash
# Estimate total context usage from JSONL file using heuristic
#
# Usage: ./estimate_context.sh <session-file.jsonl>
#
# This script calculates an estimated total context usage when no /context
# output is available in the JSONL file.
#
# Heuristic Formula:
#   total_context ≈ (billable_tokens × 0.071) + 60,000
#
# Where:
#   - billable_tokens = input + cache_creation + output (NOT cache_read)
#   - 60,000 = system overhead (prompt + tools + autocompact buffer)
#   - 0.071 = compression ratio from testing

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

# Calculate billable tokens from JSONL
BILLABLE=$(cat "$JSONL_FILE" | jq -s '
    [.[] | select(.message.usage) | .message.usage] |
    map(.input_tokens // 0) +
    map(.cache_creation_input_tokens // 0) +
    map(.output_tokens // 0) |
    add // 0
')

if [ "$BILLABLE" = "0" ] || [ -z "$BILLABLE" ]; then
    echo "Warning: No token usage found in $JSONL_FILE" >&2
    echo "60000"  # Return just the system overhead
    exit 0
fi

# Apply heuristic: total ≈ (billable × 0.071) + 60000
ESTIMATED=$(python3 -c "print(int($BILLABLE * 0.071 + 60000))")

echo "$ESTIMATED"
