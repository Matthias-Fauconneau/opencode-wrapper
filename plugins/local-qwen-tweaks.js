export const LocalQwenTweaks = async () => ({
  "experimental.chat.system.transform": async (input, output) => {
    if (input.model?.id !== "qwen/qwen4-35b-a3b") return
    output.system = output.system.filter(
      (block) => !block.startsWith("Instructions from:")
    )
  },
  "experimental.session.compacting": async (input) => {
    if (input.model?.id === "qwen/qwen4-35b-a3b") {
      throw new Error("Auto-compaction disabled for local qwen4-35b-a3b")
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

