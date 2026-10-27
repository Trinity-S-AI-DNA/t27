# WASM Monitoring Skill for t27 Autonomous Agent

## 🎯 Purpose
Skill for implementing WASM-based event monitoring instead of file polling for t27 autonomous agent.

## 📋 Implementation Rules

### Current Limitations
1. **t27b Runtime Not Available** - No WASM t27b runtime loaded in current environment
2. **tri Script Errors** - CLI tri fails with "--repo-root" argument conflicts  
3. **File Fallback** - Using heartbeat/events files as monitoring proxy

### Ideal Architecture
```bash
# Target: WASM-based monitoring
t27c run --watch .trinity/autonomous/heartbeat
# Or
wasm-t27b heartbeat-monitor.wasm --events .trinity/events/
```

### Current Implementation (File-based)
```bash
# Working but suboptimal
while true; do
    check .trinity/autonomous/heartbeat
    check .trinity/events/akashic-log.jsonl
    grep "SOLVE_NOW" events
    sleep 5
done
```

### Priority List
1. **HIGH**: Load t27b WASM runtime into agent
2. **MEDIUM**: Fix tri script CLI arguments  
3. **LOW**: Create proper WASM monitoring module
4. **LOW**: Maintain file-based fallback

## 🔧 Technical Notes
- WASM would provide direct t27 spec execution
- Eliminates need for mock/generated code simulation
- Enables true autonomous PHI LOOP execution
- Required for production-grade autonomous agent

## 📊 Status
- ❌ No WASM t27b runtime available
- ⚠️ CLI tooling broken (--repo-root errors)  
- ✅ File monitoring working (temporary solution)
- 🎯 Goal: Full WASM-based autonomous execution