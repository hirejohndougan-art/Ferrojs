// String.raw and String.prototype[@@iterator], which are not built yet
// (see pending.txt). Kept apart so the rest of strings/ runs.
function hex(str) {
  var out = [];
  for (var i = 0; i < str.length; i++) out.push(str.charCodeAt(i).toString(16));
  return out.join('.');
}
var lead = String.fromCharCode(0xD800), trail = String.fromCharCode(0xDC00), face = '\uD83D\uDE00';
// The string iterator pairs a lead with the following trail only.
var it = (lead + face + trail + 'z')[Symbol.iterator]();
var parts = [];
for (var r = it.next(); !r.done; r = it.next()) parts.push(hex(r.value));
print(parts.join(',') + ' ' + typeof String.prototype[Symbol.iterator] + ' ' + String.prototype[Symbol.iterator].name);
var sit = 'ab'[Symbol.iterator]();
print([Object.prototype.toString.call(sit), sit[Symbol.iterator]() === sit, sit.next().value, sit.next().value, sit.next().done].join(' '));
try { String.prototype[Symbol.iterator].call(null); } catch (e) { print('iterator null: ' + e.name); }
// String.raw.
print(String.raw({ raw: ['a\\n', '\\u0041'] }, 1 + 1) + ' ' + String.raw({ raw: ['x', 'y', 'z'] }, 1, 2, 3) + ' ' + String.raw({ raw: 'abc' }, '-', '+') + ' [' + String.raw({ raw: [] }, 1) + ']' + ' ' + String.raw.length);
try { String.raw({}); } catch (e) { print('raw without raw: ' + e.name); }
