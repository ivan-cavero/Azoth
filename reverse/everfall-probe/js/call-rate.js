const counters = {};
register('hook', function (va, expected) {
  const target = checkedTarget(va, expected);
  const counter = Memory.alloc(8);
  const code = new CModule(`
    #include <gum/guminterceptor.h>
    extern volatile gint counter;
    void onEnter(GumInvocationContext * ic) { g_atomic_int_add(&counter, 1); }
  `, { counter });
  counters[va] = { counter, code };
  Interceptor.attach(target, code);
  Interceptor.flush();
  return null;
});
register('stats', function () {
  return Object.fromEntries(Object.entries(counters).map(([va, c]) => [va, c.counter.readU32()]));
});
register('teardown', function () {
  Interceptor.detachAll();
  Interceptor.flush();
  return null;
});
