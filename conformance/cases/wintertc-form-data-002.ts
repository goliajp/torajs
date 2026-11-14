// FormData entries made from a Blob: a Blob that is no File becomes a
// File named "blob" over the same bytes, a file name makes a File of
// that name, and a File given without one is kept as it is (XHR §5.1
// "create an entry"). bun 1.4.4 differs on all three (a Blob's File has
// no name, a File is always copied, a given name is dropped); the
// expected output follows the standard.
const fd = new FormData();
const b = new Blob(["hi"], { type: "text/plain" });
fd.append("blob", b);
const f = fd.get("blob") as File;
console.log(f instanceof File, f.name, f.size, f === (b as any));
fd.set("named", b, "x.txt");
console.log((fd.get("named") as File).name, (fd.get("named") as File).size);
const file = new File(["abc"], "orig.txt");
fd.append("file", file);
console.log(fd.get("file") === file, (fd.get("file") as File).name);
fd.append("file2", file, "renamed.txt");
console.log(fd.get("file2") === file, (fd.get("file2") as File).name);
fd.append("s", "plain");
console.log(typeof fd.get("s"), [...fd.keys()].join(","));
