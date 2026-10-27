# Command: /loop [task | issues | epic]

The `/loop` command initiates a full PHI LOOP development cycle for the specified target.

## Usage
- `/loop <task_description>`: Start PHI LOOP for a specific task.
- `/loop issues`: Start PHI LOOP for the current issue bound to the session.
- `/loop epic`: Start PHI LOOP for the current epic/ticket.

## Execution Protocol (PHI LOOP)
When `/loop` is invoked, the agent MUST transition into the following 9-phase ring:

1. **Issue** $\rightarrow$ Define requirement/problem.
2. **Spec** $\rightarrow$ Author/update `.t27` specification.
3. **TDD** $\rightarrow$ Write `test`/`invariant` blocks inside the spec.
4. **Impl** $\rightarrow$ Implement logic in `.t27`.
5. **Gen** $\rightarrow$ Run `tri gen` to produce backend code.
6. **Seal** $\rightarrow$ Verify generated output and create an immutable hash seal.
7. **Verify** $\rightarrow$ Run `tri test` and conformance checks.
8. **Land** $\rightarrow$ Merge changes to the target branch.
9. **Learn** $\rightarrow$ Capture patterns in `.trinity/experience.md`.

## Constitutional Laws
- **L2 (Generation)**: Never hand-edit `gen/` files.
- **L4 (Testability)**: TDD is mandatory inside the spec.
- **L7 (Unity)**: Use `tri` tools for the pipeline.
