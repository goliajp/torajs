// an async object method read as a value, called with more arguments than it declares
// and with an explicit undefined for its defaulted parameter
var o = {
  async method(a, b = 39,) {
    console.log(a, b);
  },
};
var ref = o.method;
ref(42, undefined, 1).then(() => console.log("done", ref.length));
ref(1, 2).then(() => console.log("second"));
