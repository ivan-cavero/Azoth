// Runs in OpenCode's Code Mode, in the background, from the root of the repository. It keeps
// reading the client map until OpenCode closes. OpenCode's own automations stop by themselves
// with "different parent, agent, model or project" (2026-12-24).
const log = ".azoth/logs/client-map-loop.log"
const pauseMs = 20 * 60 * 1000
const turns = ["map-reader", "map-reader", "map-checker"]
for (let i = 0; ; i++) {
  const name = turns[i % turns.length]
  const start = Date.now()
  let line
  try {
    line = "ok " + (await agent("Do your next batch now.", { agent: name, label: name }))
  } catch (error) {
    line = "failed " + error
  }
  const seconds = Math.round((Date.now() - start) / 1000)
  const entry = `${new Date().toISOString()} ${name} ${seconds} s: ${line.replaceAll("\n", " ")}\n`
  const before = (await Bun.file(log).exists()) ? await Bun.file(log).text() : ""
  await Bun.write(log, before + entry)
  await tools.shell({ command: `Start-Sleep -Milliseconds ${pauseMs}`, timeout: 0 })
}
