// Writes of new elements into holes and past the end of dense stores,
// and string concatenation around the rope threshold (D-139's fast
// paths): every refusal the slow path makes must still happen.

function show(label, v) {
  print(label + ": " + v);
}

function attempt(f) {
  try {
    f();
    return "ok";
  } catch (e) {
    return e.name;
  }
}

(function () {
  "use strict";

  // Plain objects grown by index, in order and with gaps.
  const o = {};
  for (let i = 0; i < 40; i++) o[i] = i * 2;
  show("o[39]", o[39]);
  show("keys", Object.keys(o).length);
  const g = {};
  g[5] = "five";
  g[1] = "one";
  g[3] = "three";
  show("gaps", Object.keys(g).join());
  g[2] = "two";
  show("filled", Object.keys(g).join());

  // Arrays: a hole below the length, at the length, past it.
  const a = [0, 1, 2, 3, 4, 5, 6, 7];
  a.length = 3;
  a[1] = "x";
  show("a", a.join() + " len " + a.length);
  a[5] = "y";
  show("past", a.length + " " + (4 in a) + " " + a[5]);
  a[4] = "z";
  show("hole", a.length + " " + a.join("|"));
  const b = [];
  b[2] = "c";
  b[0] = "a";
  show("b", b.length + " " + (1 in b) + " " + b.join("-"));

  // A non-extensible object refuses new elements, holes included.
  const n = { 0: "a", 2: "c" };
  Object.preventExtensions(n);
  show("ne hole", attempt(() => { n[1] = "b"; }));
  show("ne past", attempt(() => { n[7] = "h"; }));
  show("ne overwrite", attempt(() => { n[0] = "A"; }) + " " + n[0]);
  show("ne keys", Object.keys(n).join());
  const na = [1, , 3];
  Object.preventExtensions(na);
  show("ne array hole", attempt(() => { na[1] = 2; }) + " " + (1 in na));
  show("ne array end", attempt(() => { na[3] = 4; }) + " " + na.length);

  // A non-writable length refuses elements at or past it, not below.
  const r = [1, 2, 3, 4];
  r.length = 2;
  Object.defineProperty(r, "length", { writable: false });
  show("ro end", attempt(() => { r[2] = 9; }) + " " + r.length);
  show("ro past", attempt(() => { r[3] = 9; }) + " " + r.length);
  show("ro below", attempt(() => { r[1] = 9; }) + " " + r.join());
  delete r[0];
  show("ro hole below", attempt(() => { r[0] = 7; }) + " " + r.join());

  // Prototype elements: an inherited writable element doesn't stop an own
  // one; a frozen prototype's element refuses it.
  const proto = [10, 20, 30];
  const child = Object.create(proto);
  child[1] = 21;
  show("inherit", child[1] + " " + proto[1] + " " + Object.keys(child).join());
  const fp = Object.freeze([10, 20, 30]);
  const fc = Object.create(fp);
  show("frozen proto", attempt(() => { fc[1] = 21; }) + " " + fc[1]);
  show("frozen proto new", attempt(() => { fc[5] = 1; }) + " " + fc[5]);

  // String concatenation at the rope threshold (13 units) and around it.
  let s = "";
  const lens = [];
  for (let i = 0; i < 30; i++) {
    s = s + String.fromCharCode(97 + (i % 26));
    if (i >= 10 && i <= 15) lens.push(s.length + ":" + s[s.length - 1] + s[0]);
  }
  show("concat", lens.join());
  show("pieces", "abcdef" + "ghijkl");
  show("pieces13", "abcdef" + "ghijklm");
  show("empty", ("" + "") === "" ? "same" : "different");
  show("left empty", "" + "abcdefghijklmnop");
  show("right empty", "abcdefghijklmnop" + "");
  let t = "0123456789";
  t = t + t;
  t = t + t;
  show("doubled", t.length + " " + t[37] + " " + t.slice(18, 22));
  show("mixed", "n=" + 1.5 + "|" + true + "|" + null);
})();

// Sloppy-mode refusals are silent.
const frozenish = { 0: "a" };
Object.preventExtensions(frozenish);
frozenish[1] = "b";
frozenish[9] = "j";
show("sloppy", Object.keys(frozenish).join());
const ro = [1, 2];
Object.defineProperty(ro, "length", { writable: false });
ro[2] = 3;
show("sloppy ro", ro.length + " " + (2 in ro));
