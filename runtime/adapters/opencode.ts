// TrueNorth edit check for OpenCode, saved as .opencode/plugins/truenorth-check-edit.ts.
//
// Before an edit tool runs, this passes the call to `truenorth-mcp check-edit`, which
// blocks an implementation edit unless a TDD cycle is at red or green. Exit 2 blocks the
// call by throwing. Any other failure, such as truenorth-mcp missing from PATH, logs a
// warning and lets the edit run unchecked.
import { spawnSync } from "node:child_process";

const EDIT_TOOLS = new Set(["edit", "write", "multiedit", "apply_patch", "patch"]);

export const TrueNorthCheckEdit = async ({ directory }: { directory: string }) => ({
  "tool.execute.before": async (input: { tool: string }, output: { args: unknown }) => {
    if (!EDIT_TOOLS.has(input.tool)) return;
    const result = spawnSync("truenorth-mcp", ["check-edit", "--payload", "opencode"], {
      cwd: directory,
      input: JSON.stringify({
        cwd: directory,
        tool_name: input.tool,
        tool_input: output.args,
      }),
      encoding: "utf8",
      timeout: 30_000,
    });
    if (result.status === 2) {
      throw new Error(result.stderr.trim() || "truenorth-mcp blocked the edit");
    }
    if (result.error || result.status !== 0) {
      const cause = result.error?.message ?? `exit ${result.status}`;
      console.warn(`truenorth-mcp check-edit did not run (${cause}), so the edit was not checked.`);
    }
  },
});
