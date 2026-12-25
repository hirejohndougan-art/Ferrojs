// Untagged template literals: TemplateLiteral evaluation (ECMA-262
// 13.2.8.6), substitutions converted with ToString (hint "string"), not
// the "default" hint that `+` uses.

// Plain strings, empty pieces and adjacent substitutions.
print(`plain`);
print(`` === "");
print(`${1}${2}${3}`);
print(`[${""}]`);
print(typeof `x`);

// Each substitution goes through ToString.
print(`${undefined} ${null} ${true} ${false}`);
print(`${0} ${-0} ${1.5} ${1e21} ${0.000001} ${1e-7} ${NaN} ${-Infinity}`);
print(`${[1, [2, 3]]} ${[]} ${[null, undefined]}`);
print(`${{}}`);
print(`${function () {} instanceof Object}`);

// Hint "string": toString is tried before valueOf, the reverse of `+`.
const both = {
  toString() { return "S"; },
  valueOf() { return "V"; },
};
print(`${both}` + "|" + ("" + both) + "|" + String(both));

// toString returning an object falls back to valueOf.
const fallback = {
  toString() { return {}; },
  valueOf() { return 42; },
};
print(`${fallback}`);

// Symbol.toPrimitive receives the hint.
const hinted = {
  [Symbol.toPrimitive](hint) { return hint; },
};
print(`${hinted}` + "/" + (hinted + ""));

// Substitutions run left to right, and each is converted before the next
// expression is evaluated.
const log = [];
const tracer = (name) => ({
  toString() { log.push("str " + name); return name; },
});
const r = `${(log.push("eval a"), tracer("a"))}-${(log.push("eval b"), tracer("b"))}`;
print(r);
print(log.join(", "));

// A Symbol substitution throws TypeError; earlier side effects stay.
let before = 0;
try {
  print(`${before++}${Symbol("s")}`);
} catch (e) {
  print(e.name + " " + (e instanceof TypeError) + " " + before);
}

// A throwing toString propagates out of the template.
try {
  print(`${{ toString() { throw new RangeError("x"); } }}`);
} catch (e) {
  print(e.name);
}

// Neither method gives a primitive: TypeError.
try {
  print(`${{ toString() { return {}; }, valueOf() { return {}; } }}`);
} catch (e) {
  print(e.name);
}

// Escapes in the cooked value.
print(`a\tb`.length + " " + `\x41\u0042\u{43}\u{1F600}`.length);
print(`\`` + `\${` + `$` + `$${1}` + `{}`);
print(`\0` === "\0");
print(`line1\
line2`);
print(`\'\"` === "'\"");

// A literal newline stays in the value.
print(`a
b`.split("\n").length);

// Nesting and expressions inside substitutions.
const n = 3;
print(`outer ${`inner ${n * 2} ${`deep ${n > 2 ? "yes" : "no"}`}`} end`);
print(`${[1, 2, 3].map((x) => `<${x}>`).join("")}`);
print(`${{ a: 1 }.a}${(() => "f")()}`);
print(`${n}${n}`.length);

// Templates are fresh strings each time; equality is by value.
const make = (x) => `v${x}`;
print(make(1) === make(1));
print(make(1) === "v1");

// Templates in other positions.
const key = `k${n}`;
const obj = { [`p${n}`]: `val` };
obj[key] = 7;
print(obj.p3 + " " + obj.k3);
switch (`s${1}`) {
  case "s1": print("switch ok"); break;
  default: print("switch bad");
}
print(`${n}` == 3);
print(`a` < `b`);

// Long and repeated building.
let acc = "";
for (let i = 0; i < 50; i++) acc = `${acc}${i % 10}`;
print(acc.length + " " + acc.slice(0, 12));
