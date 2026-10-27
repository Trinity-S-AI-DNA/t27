# AEL v2.0 - Autonomous Execution Loop Documentation

## Overview

The Autonomous Execution Loop (AEL v2.0) is the core development workflow for the Trinity ecosystem. It enables AI agents to execute complete software engineering cycles without human intervention, following the 9-phase PHI LOOP protocol while respecting all constitutional laws.

## Access Points

### 1. Command Interface
```bash
# In any chat with MCP-connected agents:
/loop "Implement user authentication"
/loop issues              # Current bound issue
/loop epic               # Current epic/ticket
```

### 2. MCP Tools
```json
{
  "name": "t27_loop_command",
  "description": "Execute 9-phase PHI LOOP autonomously",
  "inputSchema": {
    "mode": "task|issues|epic",
    "target": "task_description"
  }
}
```

### 3. Direct API
```javascript
// Via MCP protocol
POST /mcp
{
  "method": "tools/call",
  "params": {
    "name": "t27_loop_command",
    "arguments": {
      "mode": "task",
      "target": "Build calculator module"
    }
  }
}
```

## Execution Flow

### Phase 1: OBSERVE (Agent E)
- Analyze task context
- Read `.trinity/current-issue.md`
- Check ring and phase state
- Gather relevant files

### Phase 2: PLAN (Agent T)
- Break task into subtasks
- Identify required skills
- Estimate complexity and dependencies
- Use `todo_write` for tracking

### Phase 3: DELEGATE (Agents C/V)
- Spawn Creator Agent (implementation)
- Spawn Verifier Agent (validation)
- Coordinate parallel execution
- Monitor agent progress

### Phase 4: VERIFY (Agent V)
- Run conformance tests via `tri-pipeline`
- Check L1-L7 law compliance
- Ensure quality standards
- Handle toxic regressions

### Phase 5: SYNTHESIZE (Agent L)
- Combine agent results
- Resolve conflicts
- Create cohesive solution
- Prepare for integration

### Phase 6: LEARN (Agent L)
- Call Learner Agent
- Update `.trinity/experience.md`
- Save ring-specific learnings
- Improve future execution

## PHI LOOP Integration

The AEL v2.0 orchestrates the 9-phase PHI LOOP:

1. **Issue** → Define requirement/problem
2. **Spec** → Write .t27 specification with TDD
3. **TDD** → Write test/invariant blocks
4. **Impl** → Implement logic in .t27
5. **Gen** → Run `tri gen` for backend
6. **Seal** → Create immutable hash
7. **Verify** → Run `tri test` and conformance
8. **Land** → Merge changes to branch
9. **Learn** → Update experience.md

## Constitutional Compliance

- **L1 (TRACEABILITY)**: All changes linked to issues
- **L2 (GENERATION)**: No hand-editing of `gen/` files
- **L3 (PURITY)**: ASCII-only, English identifiers
- **L4 (TESTABILITY)**: TDD mandatory inside specs
- **L5 (IDENTITY)**: φ² + 1/φ² = 3 mathematical correctness
- **L6 (CEILING)**: NUMERIC-STANDARD-001 compliance
- **L7 (UNITY)**: Use `tri` tools, not shell scripts

## Error Handling

### Phase Transition Failures
- If phase completion marker not detected, loop remains in current phase
- Agent retries with corrective action
- After 3 failures, loop enters error recovery mode

### Law Violations
- L1-L7 violations trigger immediate rollback
- Specification restored, never generated code
- Violation recorded in experience.md

### System Errors
- Network timeouts: Loop waits and retries
- Resource limits: Loop scales down complexity
- External failures: Loop adapts scope

## Monitoring and Debugging

### Loop State Tracking
```json
{
  "loopId": "loop-1640732160000",
  "currentPhase": 3,
  "mode": "task",
  "target": "Build calculator",
  "startTime": "2023-12-27T18:16:00Z",
  "phaseTransitions": [
    {"phase": 1, "start": "2023-12-27T18:16:00Z", "end": "2023-12-27T18:17:30Z"},
    {"phase": 2, "start": "2023-12-27T18:17:30Z", "end": "2023-12-27T18:19:15Z"},
    {"phase": 3, "start": "2023-12-27T18:19:15Z", "active": true}
  ]
}
```

### Health Monitoring
- Queen Health: Aggregate agent performance metrics
- Swarm Health: Toxic verdict rate and recovery status  
- Loop Health: Phase completion rates and error rates
- System Health: Resource usage and error rates

## Deployment

### Server Configuration
```json
{
  "mcpServers": {
    "ael-v2-loop": {
      "command": "node",
      "args": ["scripts/ael-v2-loop-server.js"],
      "env": {
        "PROJECT_ROOT": "/Users/playra/t27",
        "AEL_VERSION": "2.0"
      }
    }
  }
}
```

### Tool Registration
- Update `specs/t27mcp/service.t27` to include `t27_loop_command`
- Update `EXPECTED_MOUNTED` array
- Test MCP server connectivity

### Command Registration
- Update `.trinity/commands/loop.md` with usage guidelines
- Ensure command is accessible via constitutional stack
- Test command execution

## Best Practices

### For Agents
1. **Use completion markers**: Always emit "Phase complete: [Name] -> Phase [N]: [Name]"
2. **Respect laws**: Never violate L1-L7 during execution
3. **Maintain state**: Keep loop state between tool calls
4. **Handle errors**: Gracefully handle failures and retry

### For Users
1. **Clear task descriptions**: Use specific, actionable language
2. **Monitor progress**: Check loop state periodically
3. **Intervene rarely**: Let the loop run autonomously
4. **Review results**: Check experience.md for learnings

### For Administrators
1. **Monitor health**: Track Queen and Swarm health metrics
2. **Update laws**: Constitutional changes require loop updates
3. **Scale resources**: Monitor resource usage and adjust
4. **Audit logs**: Review execution logs for optimization

## Examples

### Example 1: Simple Calculator
```bash
/loop "Implement a calculator with add, subtract, multiply, divide"
```

### Example 2: Issue-Driven Development
```bash
# First bind issue (manually or via automation)
/loop issues  # Executes on current issue
```

### Example 3: Epic-Level Development
```bash
/loop epic  # Executes on current epic/ticket
```

## Troubleshooting

### Common Issues
1. **Phase stuck**: Check for missing completion markers
2. **Law violations**: Review specification for L1-L7 compliance
3. **MCP errors**: Verify server connectivity and configuration
4. **Resource limits**: Scale down task complexity

### Recovery Procedures
1. **Manual intervention**: Use `tri skill begin` to restart
2. **Rollback**: Restore from last clean seal
3. **Scale down**: Simplify task and retry
4. **Restart loop**: Clear state and reinitialize

## Future Enhancements

### Planned Features
- **Adaptive scaling**: Automatically adjust task complexity
- **Multi-agent coordination**: Parallel execution across multiple agents
- **Experience sharing**: Cross-loop knowledge transfer
- **Predictive optimization**: AI-driven task prioritization

### Integration Roadmap
- **Openbot integration**: Native support in Openbot runtime
- **BrowserOS NEO**: Direct integration via MCP
- **TRI CLAW**: Enhanced Telegram bot capabilities
- **CI/CD**: Automated loop execution in pipelines

---

**AEL v2.0 - The future of AI-driven software engineering, today.**

*φ² + 1/φ² = 3 | TRINITY*