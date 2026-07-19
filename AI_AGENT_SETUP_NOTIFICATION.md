# 🚨 AI Agent Setup Required

**Gibraltar-Task has been initialized with AI agent integration support.**

## Required Actions for AI Agents

### 1. Update Your Tool Instruction Files

Add the following to your AI tool instruction files:

#### For Claude Code (CLAUDE.md):
```markdown
## Gibraltar-Task Integration

This project uses Gibraltar-Task for AI-ready task management.

**Essential Reference**: See `AGENTIC_AI_TASKGUARD_GUIDE.md` for complete AI collaboration guide.

### Quick Commands
- `gibraltar-task init` - Initialize Gibraltar-Task
- `gibraltar-task create --title "Task" --area backend --priority high` - Create tasks
- `gibraltar-task list` - View all tasks
- `gibraltar-task validate` - Check dependencies
- `gibraltar-task update status <task-id> doing` - Update status

### Workflow
1. Use CLI commands for ALL task metadata updates
2. Create tasks across different areas (setup, backend, api, frontend, etc.)
3. Set dependencies with `gibraltar-task update dependencies <task-id> "dep1,dep2"`
4. Validate frequently with `gibraltar-task validate`
```

#### For Other AI Tools (GEMINI.md, etc.):
```markdown
## Gibraltar-Task Integration

**Reference**: `AGENTIC_AI_TASKGUARD_GUIDE.md`

Use Gibraltar-Task CLI commands for deterministic task management:
- Create: `gibraltar-task create --title "Task" --area <area> --priority <priority>`
- Update: `gibraltar-task update status <task-id> <status>`
- Dependencies: `gibraltar-task update dependencies <task-id> "dep1,dep2"`
- Validate: `gibraltar-task validate`
```

### 2. Key Integration Points

- **CLI-First**: Always use `gibraltar-task update` commands instead of manual file editing
- **Area Distribution**: Spread tasks across multiple areas to avoid ID conflicts
- **Validation**: Run `gibraltar-task validate` frequently to check dependencies
- **Granular Updates**: Use `gibraltar-task task update <task-id> <item> done` for checklist items

### 3. Success Metrics

Your Gibraltar-Task integration is working correctly when:
- ✅ Tasks are distributed across multiple areas
- ✅ Dependencies form clear chains
- ✅ `gibraltar-task validate` shows no errors
- ✅ All metadata updates use CLI commands
- ✅ No template content remains in tasks

## Next Steps

1. **Read** `AGENTIC_AI_TASKGUARD_GUIDE.md` thoroughly
2. **Update** your tool instruction files with Gibraltar-Task integration
3. **Test** the workflow with a few sample tasks
4. **Validate** your setup with `gibraltar-task validate`

---

**This file can be deleted once you've completed the AI agent integration setup.**
