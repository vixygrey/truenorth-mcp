// TrueNorth edit check for Oh My Pi, saved as .omp/hooks/pre/truenorth-check-edit.ts.
//
// Before an `edit` or `write` runs, this passes the call to `truenorth-mcp check-edit`,
// which blocks an implementation edit unless a TDD cycle is at red or green. Exit 2 blocks
// the call. Any other failure, such as truenorth-mcp missing from PATH, logs a warning and
// lets the edit run unchecked.
import { spawnSync } from "node:child_process";

interface ToolCallEvent {
  toolName: string;
  input: unknown;
}

interface ExtensionAPI {
  on(
    event: "tool_call",
    handler: (
      event: ToolCallEvent,
      ctx: { cwd: string },
    ) => Promise<{ block: true; reason: string } | undefined>,
  ): void;
}

const EDIT_TOOLS = new Set(["edit", "write"]);

export default function (pi: ExtensionAPI): void {
  pi.on("tool_call", async (event, ctx) => {
    if (!EDIT_TOOLS.has(event.toolName)) return undefined;
    const result = spawnSync("truenorth-mcp", ["check-edit", "--payload", "oh-my-pi"], {
      cwd: ctx.cwd,
      input: JSON.stringify({
        cwd: ctx.cwd,
        tool_name: event.toolName,
        tool_input: event.input,
      }),
      encoding: "utf8",
      timeout: 30_000,
    });
    if (result.status === 2) {
      return {
        block: true,
        reason: result.stderr.trim() || "truenorth-mcp blocked the edit",
      };
    }
    if (result.error || result.status !== 0) {
      const cause = result.error?.message ?? `exit ${result.status}`;
      console.warn(`truenorth-mcp check-edit did not run (${cause}), so the edit was not checked.`);
    }
    return undefined;
  });
}
