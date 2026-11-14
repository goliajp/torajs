// An array literal holding a call to an untyped function, then pushed
// or written a call of the same function that answers another type.

function scale(x, k) {
  return x * k;
}

const xs = [scale(1, 2)];
xs.push(scale(1n, 2n));
console.log(xs.length, typeof xs[0], typeof xs[1]);
console.log(String(xs[0]), String(xs[1]));

const ys = [scale(3, 4), scale(5, 6)];
ys[1] = scale(7n, 8n);
console.log(String(ys[0]), String(ys[1]), typeof ys[1]);

function cat(a, b) {
  return a + b;
}

const zs = [cat(1, 2)];
zs.push(cat("x", "y"));
console.log(zs.length, typeof zs[0], typeof zs[1], String(zs[1]));
