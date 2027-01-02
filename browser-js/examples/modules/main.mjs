import basket from "./data.json" with { type: "json" };
import { total } from "./math.mjs";

const answer = await Promise.resolve(total(basket));
console.log("Basket total", answer);
console.log("Loaded from", import.meta.url);
