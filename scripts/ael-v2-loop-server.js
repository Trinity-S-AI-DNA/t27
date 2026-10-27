#!/usr/bin/env node

// AEL v2.0 Loop Server - MCP server for Autonomous Execution Loop
// Implements the /loop command with 9-phase PHI LOOP execution

const { Server } = require("@modelcontextprotocol/sdk/server/index.js");
const { StdioServerTransport } = require("@modelcontextprotocol/sdk/server/stdio.js");
const { 
  CallToolRequestSchema,
  ListToolsRequestSchema,
  Tool
} = require("@modelcontextprotocol/sdk/types.js");

const AEL_SERVER = new Server(
  {
    name: "ael-v2-loop",
    version: "1.0.0",
    description: "AEL v2.0 Autonomous Execution Loop - Full 9-phase PHI LOOP execution"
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
AEL_SERVER.setRequestHandler(ListToolsRequestSchema, async () => {
  return {
    tools: [
      {
        name: "t27_loop_command",
        description: "Execute a full 9-phase PHI LOOP development cycle autonomously",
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
      }
    ]
  };
});

// Execute loop command
AEL_SERVER.setRequestHandler(CallToolRequestSchema, async (request) => {
  const { name, arguments: args } = request.params;
  
  if (name === "t27_loop_command") {
    const { mode, target } = args;
    
    // Create loop ID for tracking
    const loopId = `loop-${Date.now()}`;
    
    // Initialize loop state
    const loopState = {
      id: loopId,
      mode: mode,
      target: target,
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
      errors: []
    };
    
    activeLoops.set(loopId, loopState);
    
    // Phase 1: Issue
    loopState.phaseStartTimes[0] = new Date().toISOString();
    
    return {
      content: [
        {
          type: "text",
          text: `🚀 AEL v2.0 LOOP INITIATED\n\nLoop ID: ${loopId}\nMode: ${mode}\nTarget: ${target || "current issue/epic"}\n\n📋 Phase 1/9: Issue Analysis\nDefining the requirement or problem...\n\nTransition marker: "Phase complete: Issue -> Phase 2: Spec"`
        }
      ]
    };
  }
  
  throw new Error(`Unknown tool: ${name}`);
});

// Health check endpoint
AEL_SERVER.setRequestHandler({ method: "tools/call" }, async (request) => {
  // Additional health and status checks can be added here
  return {
    content: [
      {
        type: "text", 
        text: "AEL v2.0 Loop Server: Active\nActive Loops: " + activeLoops.size
      }
    ]
  };
});

// Start the server
const transport = new StdioServerTransport();
AEL_SERVER.connect(transport);
transport.start().catch(console.error);