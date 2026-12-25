// Tagged templates (ECMA-262 13.3.11, GetTemplateObject 13.2.8.4).
// FerroJS reports them as not supported yet, so the harness skips this
// file until they are built (Phase 2); then it is checked like any other.

const show = (strings, ...subs) =>
  JSON.stringify(strings) + " " + JSON.stringify(strings.raw) + " " +
  JSON.stringify(subs);

// Cooked and raw strings, substitutions passed as values (no ToString).
print(show`a${1}b${"two"}c`);
print(show``);
print(show`${0}`);
print(show`x\ty\n${[1, 2]}`);
print(show`\u0041\x42 \\ \``);

// The template object: frozen arrays, raw is non-enumerable.
const grab = (s) => s;
const t = grab`p${1}q`;
print(Array.isArray(t) + " " + Object.isFrozen(t) + " " +
  Object.isFrozen(t.raw) + " " + Array.isArray(t.raw));
print(Object.keys(t).join(",") + " " + t.length + " " + t.raw.length);
print(Object.getOwnPropertyDescriptor(t, "raw").enumerable);

// One template object per site, reused on every evaluation of that site;
// two identical sites get different objects.
const site = () => grab`same`;
print(site() === site());
print(grab`same` === grab`same`);
const sites = [];
for (let i = 0; i < 3; i++) sites.push(grab`loop${i}`);
print(sites[0] === sites[1] && sites[1] === sites[2]);

// Substitutions are not converted: objects and symbols arrive as-is.
const sym = Symbol("s");
const ident = (s, ...v) => v;
const o = {};
const got = ident`${o}${sym}`;
print((got[0] === o) + " " + (got[1] === sym));

// Invalid escapes are allowed in tagged templates: cooked is undefined.
const cooked = (s) => String(s[0]) + " " + s.raw[0];
print(cooked`\unicode`);
print(cooked`\xg`);
print(cooked`\01`);

// String.raw.
print(String.raw`a\nb${1}c\u0041`);
print(String.raw({ raw: ["x", "y", "z"] }, 1, 2, 3));
print(String.raw({ raw: "abc" }, "-", "+"));

// The tag's `this` and member tags.
const obj = {
  name: "obj",
  tag(s, v) { return this.name + ":" + s.join("_") + v; },
};
print(obj.tag`l${9}r`);
print(obj["tag"]`m${8}`);

// Tags that return functions chain.
const curry = (s1) => (s2) => s1[0] + "+" + s2[0];
print(curry`first``second`);

// Evaluation order: the tag expression, then substitutions left to right.
const log = [];
const tagFn = () => { log.push("tag"); return (s, ...v) => v.join(""); };
const r = tagFn()`${(log.push("a"), "A")}${(log.push("b"), "B")}`;
print(r + " " + log.join(","));

// A throwing tag or substitution propagates.
try {
  ((s) => { throw new RangeError("t"); })`x`;
} catch (e) {
  print(e.name);
}
try {
  null`x`;
} catch (e) {
  print(e.name);
}
