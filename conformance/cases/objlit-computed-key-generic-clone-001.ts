// computed keys of an object literal in a function body that is
// checked as a specialization (untyped or generic parameters)
function data(x) {
  var o = { ["k" + 1]: 5, plain: x };
  console.log("data", o.k1, o.plain, Object.keys(o).join(","));
}
data(1);

function method<T>(x: T) {
  var o = {
    ["m" + 1]() {
      return 7;
    },
  };
  console.log("method", typeof o.m1, o.m1(), x);
}
method("a");

function accessor(x) {
  var o = {
    get ["g" + 1]() {
      return x * 2;
    },
  };
  console.log("accessor", o.g1);
}
accessor(4);

function symbolGen(inputs) {
  function count() {
    return inputs.length;
  }
  var numbers = {
    *[Symbol.iterator]() {
      var i = 0;
      while (true) {
        yield 100 + i++;
      }
    },
  };
  var it = numbers[Symbol.iterator]();
  console.log("symbol generator", it.next().value, it.next().value, count());
}
symbolGen([1, 2]);
