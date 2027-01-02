// Deterministic workload for a single trusted script. No timers, external data or network.
(async () => {
    const ids = new WeakMap();
    const prices = new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR" });
    const durations = new Intl.DurationFormat("en", {style: "digital"});
    let closed = 0;
    let errors = 0;
    let total = 0;
    for (let i = 0; i < 10000; i++) {
        const id = Symbol("cart");
        ids.set(id, i);
        try {
            using item = {
                [Symbol.dispose]() {
                    if (!ids.delete(id)) throw Error("Resource disposed twice");
                    closed++;
                }
            };
            if (i % 100 === 0) {
                if (prices.format(123456.5) !== "₹1,23,456.50") throw Error("Currency mismatch");
                if (durations.format({minutes: 1, seconds: 2}) !== "0:01:02") throw Error("Clock mismatch");
                await Promise.resolve();
            }
            total += ids.get(id);
            if (i % 10 === 0) throw Error("Expected");
        } catch (e) {
            if (e.message !== "Expected") throw e;
            errors++;
        }
        if (ids.has(id)) throw Error("Stale item");
    }
    if (closed !== 10000 || errors !== 1000 || total !== 49995000) throw Error("Totals differ");
    return "PASS 10000 cleanups, 1000 handled exceptions, 100 promise resumptions, sum " + total;
})();
