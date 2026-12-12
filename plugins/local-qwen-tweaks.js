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
})

