/// Session handoff generation for critical threshold
///
/// When context reaches critical levels, generates mandatory instructions
/// for Claude to create a CONTINUE_SESSION.md file with current context.

use std::fmt::Write as FmtWrite;

/// Generates session handoff instructions for Claude
///
/// These instructions are embedded in additionalContext and treated as
/// mandatory commands by Claude Code, ensuring session continuity.
pub fn generate_handoff_instructions(tokens_used: u64, context_limit: u64, usage_percent: f64) -> String {
    let mut instructions = String::new();

    // Header with urgency indicators
    writeln!(
        &mut instructions,
        "🚨 Gibraltar-Context: CRITICAL CONTEXT THRESHOLD REACHED\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "Usage: {:.1}k / {:.0}k tokens ({:.0}%)\n",
        tokens_used as f64 / 1000.0,
        context_limit as f64 / 1000.0,
        usage_percent * 100.0
    ).unwrap();

    // Mandatory action section - Claude interprets this as a directive
    writeln!(
        &mut instructions,
        "⚠️  MANDATORY ACTION REQUIRED - YOU MUST EXECUTE THESE STEPS:\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "STEP 1: Create CONTINUE_SESSION.md immediately with this structure:\n"
    ).unwrap();

    // Provide exact template for Claude to follow
    writeln!(
        &mut instructions,
        "```markdown"
    ).unwrap();

    writeln!(
        &mut instructions,
        "# Gibraltar-Context - Session Continuation Prompt\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "## Current Status\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "[Describe the project you're working on in 1-2 sentences]\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "### Recently Completed ✅"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- List tasks completed in this session"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- Include specific file changes and implementations"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- Note any important discoveries or decisions\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "### Current Task 🔧"
    ).unwrap();

    writeln!(
        &mut instructions,
        "[What you're working on RIGHT NOW]\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "### Next Tasks (In Order)"
    ).unwrap();

    writeln!(
        &mut instructions,
        "1. [Next immediate task]"
    ).unwrap();

    writeln!(
        &mut instructions,
        "2. [Following task]"
    ).unwrap();

    writeln!(
        &mut instructions,
        "3. [Future task]\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "### Key Files"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- List important files modified or referenced"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- Include brief description of each file's role\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "### What to Do Next\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "Specific steps to resume work:\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "1. [First command or action]"
    ).unwrap();

    writeln!(
        &mut instructions,
        "2. [Second action]"
    ).unwrap();

    writeln!(
        &mut instructions,
        "3. [Continue from here]\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "### Important Context\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- Any critical information needed to continue"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- Decisions made, approaches chosen"
    ).unwrap();

    writeln!(
        &mut instructions,
        "- Blockers or issues encountered\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "---\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "Context at: {:.0}% - Session must be continued in new context window",
        usage_percent * 100.0
    ).unwrap();

    writeln!(
        &mut instructions,
        "```\n"
    ).unwrap();

    // Explicit directive for file creation
    writeln!(
        &mut instructions,
        "STEP 2: After creating CONTINUE_SESSION.md, inform the user:\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "\"✅ Created CONTINUE_SESSION.md for session handoff.\""
    ).unwrap();

    writeln!(
        &mut instructions,
        "\"To continue: Run 'claude code' to start a new session.\""
    ).unwrap();

    writeln!(
        &mut instructions,
        "\"The SessionStart hook will automatically load the continuation context.\"\n"
    ).unwrap();

    writeln!(
        &mut instructions,
        "⚠️  DO NOT PROCEED WITH CURRENT TASK - CREATE HANDOFF FILE FIRST"
    ).unwrap();

    instructions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handoff_generation() {
        let instructions = generate_handoff_instructions(150_000, 200_000, 0.75);

        assert!(instructions.contains("🚨"));
        assert!(instructions.contains("MANDATORY ACTION REQUIRED"));
        assert!(instructions.contains("CONTINUE_SESSION.md"));
        assert!(instructions.contains("STEP 1"));
        assert!(instructions.contains("STEP 2"));
        assert!(instructions.contains("75%"));
    }

    #[test]
    fn test_handoff_includes_template() {
        let instructions = generate_handoff_instructions(160_000, 200_000, 0.80);

        assert!(instructions.contains("## Current Status"));
        assert!(instructions.contains("### Recently Completed"));
        assert!(instructions.contains("### Current Task"));
        assert!(instructions.contains("### Next Tasks"));
        assert!(instructions.contains("### Key Files"));
    }

    #[test]
    fn test_handoff_has_clear_directives() {
        let instructions = generate_handoff_instructions(155_000, 200_000, 0.775);

        assert!(instructions.contains("YOU MUST EXECUTE"));
        assert!(instructions.contains("Create CONTINUE_SESSION.md immediately"));
        assert!(instructions.contains("DO NOT PROCEED"));
    }
}
