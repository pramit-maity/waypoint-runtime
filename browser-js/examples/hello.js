const squares = [1, 2, 3, 4].map(n => n * n);
console.log("Squares", squares.join(", "));
queueMicrotask(() => console.log("Microtask finished"));
Promise.resolve(squares.reduce((sum, n) => sum + n, 0))
    .then(total => console.log("Total", total));
