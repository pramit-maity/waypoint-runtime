// Offline example covering all six cases fixed in v2.
const key = Symbol("basket");
const prices = new WeakMap([[key, 123456.5]]);
const money = new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR" });
const when = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
const region = new Intl.DisplayNames("bn", {type: "region"});
const elapsed = new Intl.DurationFormat("en", {style: "digital"});

{
    using basket = { [Symbol.dispose]() { prices.delete(key); } };
    console.log(region.of("IN"), money.format(prices.get(key)));
    console.log("Created", when.format(-1, "day"));
    console.log("Elapsed", elapsed.format({minutes: 2, seconds: 37}));
}
console.log("Cleaned up", !prices.has(key));
