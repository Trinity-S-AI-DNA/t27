#!/usr/bin/env node

// T27 Autonomous Loop MCP Server - Simplified Implementation
// Uses existing tri command and .t27 specifications for AEL v2.0

const { Server } = require("@modelcontextprotocol/sdk/server/index.js");
const { StdioServerTransport } = require("@modelcontextprotocol/sdk/server/stdio.js");
const { 
  CallToolRequestSchema,
  ListToolsRequestSchema,
  Tool
} = require("@modelcontextprotocol/sdk/types.js");

const T27_LOOP_SERVER = new Server(
  {
    name: "t27-autonomous-loop",
    version: "1.0.0",
    description: "T27 Autonomous Execution Loop - Simplified AEL v2.0 implementation"
  },
  {
    capabilities: {
      tools: {}
    }
  }
);

// Track active loops
const activeLoops = new Map();

// List available tools
T27_LOOP_SERVER.setRequestHandler(ListToolsRequestSchema, async () => {
  return {
    tools: [
      {
        name: "t27_loop_command",
        description: "Execute AEL v2.0 autonomous loop using T27 specifications",
        inputSchema: {
          type: "object",
          properties: {
            mode: {
              type: "string",
              enum: ["task", "issues", "epic"],
              description: "Execution mode: task for specific task, issues for current issue, epic for current epic"
            },
            target: {
              type: "string",
              description: "For mode 'task': the task description. For other modes: ignored"
            }
          },
          required: ["mode"]
        }
      },
      {
        name: "t27_loop_status",
        description: "Get current status of active AEL v2.0 loops",
        inputSchema: {
          type: "object",
          properties: {
            loop_id: {
              type: "string",
              description: "Specific loop ID to check, or empty for all loops"
            }
          },
          required: []
        }
      }
    ]
  };
});

// Execute loop command
T27_LOOP_SERVER.setRequestHandler(CallToolRequestSchema, async (request) => {
  const { name, arguments: args } = request.params;
  
  if (name === "t27_loop_command") {
    const { mode, target } = args;
    
    // Create loop ID for tracking
    const loopId = `ael-v2-${Date.now()}`;
    
    // Initialize loop state
    const loopState = {
      id: loopId,
      mode: mode,
      target: target || "current issue/epic",
      currentPhase: 0,
      phases: [
        "Issue: Define requirement/problem",
        "Spec: Write .t27 specification", 
        "TDD: Write test/invariant blocks",
        "Impl: Implement logic in .t27",
        "Gen: Run tri gen for backend",
        "Seal: Create immutable hash",
        "Verify: Run tri test and conformance",
        "Land: Merge changes to branch",
        "Learn: Update experience.md"
      ],
      startTime: new Date().toISOString(),
      phaseStartTimes: [],
      completions: {},
      status: "initialized"
    };
    
    activeLoops.set(loopId, loopState);
    
    // Phase 1: Issue Analysis
    loopState.phaseStartTimes[0] = new Date().toISOString();
    loopState.status = "observing";
    
    return {
      content: [
        {
          type: "text",
          text: `🚀 T27 AEL v2.0 LOOP INITIATED\n\n${formatLoopHeader(loopState)}\n\n📋 Phase 1/9: OBSERVE\n\n🎯 Task: ${loopState.target}\n🔍 Gathering context from Experience Agent and .trinity/current-issue.md...\n\n⏱️ Started: ${loopState.startTime}\n\n🔄 Next: Use transition marker \"Phase complete: OBSERVE → Phase 2: PLAN\" to advance`
        }
      ]
    };
  }
  
  if (name === "t27_loop_status") {
    const { loop_id } = args;
    
    if (loop_id) {
      const loop = activeLoops.get(loop_id);
      if (!loop) {
        return {
          content: [
            {
              type: "text",
              text: `❌ Loop ${loop_id} not found`
            }
          ]
        };
      }
      return {
        content: [
          {
            type: "text",
            text: formatLoopStatus(loop)
          }
        ]
      };
    } else {
      // Return status of all loops
      let statusText = "📊 T27 AEL v2.0 LOOPS STATUS\n\n";
      statusText += `Active Loops: ${activeLoops.size}\n\n`;
      
      for (const [loopId, loop] of activeLoops) {
        statusText += `${formatLoopStatus(loop)}\n\n`;
      }
      
      return {
        content: [
          {
            type: "text",
            text: statusText
          }
        ]
      };
    }
  }
  
  throw new Error(`Unknown tool: ${name}`);
});

// Helper function to format loop header
function formatLoopHeader(loop) {
  return `🆔 Loop ID: ${loop.id}
📝 Mode: ${loop.mode.toUpperCase()}
🎯 Target: ${loop.target}
⏰ Start: ${loop.startTime}`;
}

// Helper function to format loop status
function formatLoopStatus(loop) {
  const progress = (loop.currentPhase / 9) * 100;
  const phaseName = loop.phases[loop.currentPhase] || "Complete";
  
  return `🆔 ${loop.id}
📊 Progress: ${progress.toFixed(1)}% (${loop.currentPhase}/9 phases)
📍 Current: ${phaseName}
📝 Status: ${loop.status.toUpperCase()}
⏱️ Started: ${loop.startTime}`;
}

// Health check
T27_LOOP_SERVER.setRequestHandler({ method: "tools/call" }, async (request) => {
  return {
    content: [
      {
        type: "text",
        text: `T27 AEL v2.0 Server: ACTIVE\nActive Loops: ${activeLoops.size}\nSupported Tools: t27_loop_command, t27_loop_status`
      }
    ]
  };
});

// Start the server
const transport = new StdioServerTransport();
T27_LOOP_SERVER.connect(transport);
transport.start().catch(console.error);