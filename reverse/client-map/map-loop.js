// Runs in OpenCode's Code Mode, in the background, from the root of the repository. It keeps
// two agents reading the client map at once, one that reads and one that checks, until
// OpenCode closes. OpenCode's own automations stop by themselves with "different parent,
// agent, model or project" (2026-12-24).
const log = ".azoth/logs/client-map-loop.log"
const pauseMs = 3 * 60 * 1000
const workers = [
  { agent: "map-reader", model: "tarka/deepseek-v4.1-flash#low" },
  { agent: "map-checker", model: "tarka/deepseek-v4.1-flash#medium" },
]
let writing = Promise.resolve()
const note = (entry) =>
  (writing = writing.then(async () => {
    const before = (await Bun.file(log).exists()) ? await Bun.file(log).text() : ""
    await Bun.write(log, before + entry)
  }))
async function work({ agent: name, model }) {
  for (;;) {
    const start = Date.now()
    let line
    try {
      line = "ok " + (await agent("Do your next batch now.", { agent: name, model, label: name }))
    } catch (error) {
      line = "failed " + error
    }
    const seconds = Math.round((Date.now() - start) / 1000)
    await note(`${new Date().toISOString()} ${name} ${model} ${seconds} s: ${line.replaceAll("\n", " ")}\n`)
    await tools.shell({ command: `Start-Sleep -Milliseconds ${pauseMs}`, timeout: 0 })
  }
}
await Promise.all(workers.map(work))
