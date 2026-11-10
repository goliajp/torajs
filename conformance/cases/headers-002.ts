// append, set, delete, get, has and getSetCookie (Fetch §5.2): get
// joins every value of a name with ", " (set-cookie too), set keeps
// the first header of the name and drops the rest
const h = new Headers();
h.append("Accept", "text/html");
h.append("accept", "application/json");
console.log(h.get("ACCEPT"));
h.set("Accept", "*/*");
console.log(h.get("accept"), JSON.stringify([...h]));
h.append("X-A", "1");
h.append("x-b", "2");
h.append("X-A", "3");
console.log(h.get("x-a"));
h.set("x-a", "only");
console.log(JSON.stringify([...h]));
h.delete("X-B");
console.log(h.has("x-b"), h.get("x-b"));
h.delete("never-there");
console.log(JSON.stringify([...h]));

const c = new Headers();
console.log(JSON.stringify(c.getSetCookie()));
c.append("Set-Cookie", "a=1");
c.append("set-cookie", "b=2");
c.append("Other", "x");
c.append("SET-COOKIE", "c=3");
console.log(JSON.stringify(c.getSetCookie()));
console.log(c.get("set-cookie"));
c.set("set-cookie", "d=4");
console.log(JSON.stringify(c.getSetCookie()));

const e = new Headers({ a: "" });
console.log(JSON.stringify(e.get("a")), e.has("a"));
e.append("a", "");
console.log(JSON.stringify(e.get("a")));
