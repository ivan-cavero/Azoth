// Shared by every probe. Rust posts {probe_call:true,id,name,args}; this replies with send().
const __probeHandlers = {};
function __onRequest(request) {
  recv(__onRequest);
  if (!request || request.probe_call !== true) return;
  const reply = { probe_reply: request.id, ok: true, value: null };
  try {
    const handler = __probeHandlers[request.name];
    if (!handler) throw new Error('unknown call ' + request.name);
    const value = handler.apply(null, request.args || []);
    if (value !== undefined) reply.value = value;
  } catch (e) {
    reply.ok = false;
    reply.error = String(e);
  }
  send(reply);
}
recv(__onRequest);
function register(name, handler) { __probeHandlers[name] = handler; }
register('ping', function () { return true; });
// Verify the live bytes at a virtual address (base 0x140000000) match the file.
function checkedTarget(va, expectedHex) {
  const mod = Process.findModuleByName('NewWorld.exe');
  if (mod === null) throw new Error('NewWorld.exe not loaded');
  const target = mod.base.add(ptr(va).sub(ptr('0x140000000')));
  const bytes = new Uint8Array(target.readByteArray(expectedHex.length / 2));
  let live = '';
  for (let i = 0; i < bytes.length; i++) live += ('0' + bytes[i].toString(16)).slice(-2);
  if (live !== expectedHex) {
    throw new Error(va + ': live bytes ' + live + ', file has ' + expectedHex);
  }
  return target;
}
