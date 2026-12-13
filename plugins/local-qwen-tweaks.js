const localSessions = new Set()
const scannedDirsBySession = new Set()

export const LocalQwenTweaks = async () => ({
  "experimental.chat.system.transform": async (input, output) => {
    if (input.model?.id !== "qwen/qwen4-35b-a3b") {
      if (input.sessionID) localSessions.delete(input.sessionID)
      return
    }
    if (input.sessionID) localSessions.add(input.sessionID)
    output.system = output.system.filter(
      (block) => !block.startsWith("Instructions from:")
    )
  },
  "experimental.session.compacting": async (input) => {
    if (localSessions.has(input.sessionID)) {
      throw new Error("Auto-compaction disabled for local qwen4-35b-a3b")
    }
  },
  "tool.execute.before": async (input, output) => {
    if (!localSessions.has(input.sessionID)) return
    if (input.tool === "bash") {
      const cmd = String(output.args?.command ?? "").trim()
      if (/^(ls|find|tree|rg\s+--files)\b/.test(cmd)) {
        if (scannedDirsBySession.has(input.sessionID)) {
          throw new Error(
            "Directory listing already performed in this session. Inspect specific lines with `sed -n 'START,ENDp' <file>` or edit directly."
          )
        }
        scannedDirsBySession.add(input.sessionID)
      }
    }
  },
  "experimental.chat.messages.transform": async (input, output) => {
    if (input.model?.id !== "qwen/qwen4-35b-a3b") return
    for (const msg of output.messages ?? []) {
      for (const part of msg.parts ?? []) {
        const items = part?.state?.content
        if (part?.type !== "tool" || !Array.isArray(items)) continue
        for (const item of items) {
          if (item?.type === "text" && typeof item.text === "string" && item.text.length > 3500) {
            item.text =
              item.text.slice(0, 3500) +
              "\n\n[Truncated to 3500 chars for 8K context. Use bash `sed -n 'START,ENDp' <file>` or `rg` to inspect specific sections.]"
          }
        }
      }
    }
  },
})

