// two nested functions that share a name, each with `var`s the hoist
// rewrites, then a call into a generic-checked helper
function forEachSequenceCombination(callback: any): any {
  function test(inputs: any): void {
    var lengths = inputs.map(function (a: any) {
      return a.length;
    });
    var max = Math.max.apply(null, lengths);
    var inputsLabel = "inputs = " + JSON.stringify(inputs);
    callback(inputs, inputsLabel, max);
  }
  function* prefixes(s: any): any {
    for (var i = 0; i <= s.length; ++i) {
      yield s.slice(0, i);
    }
  }
  for (var p of prefixes("ab")) {
    test([p.split("")]);
  }
}

function check(result: any, value: any, done: any, label: any): void {
  console.log(label, JSON.stringify(result), value, done);
}

function ts(inputs, inputsLabel, max) {
  function test(options, optionsLabel) {
    var label = optionsLabel + ", " + inputsLabel;
    var it = inputs[Symbol.iterator]();
    it.next();
    check(it.next(), undefined, true, label + ": after completion");
  }
  test(undefined, "options = undefined");
}

forEachSequenceCombination(ts);
