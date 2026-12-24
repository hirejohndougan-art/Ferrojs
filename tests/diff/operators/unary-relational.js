// typeof, delete, void, in, instanceof, update operators, unary +/-,
// exponent, and relational comparisons.
var u = 1;
print('typeof ' + typeof 1 + ',' + typeof 's' + ',' + typeof true + ',' +
  typeof undefined + ',' + typeof null + ',' + typeof {} + ',' +
  typeof function () {} + ',' + typeof notDeclaredAnywhere);
print('typeof expr ' + typeof (1 + 'a') + ' ' + typeof typeof 1);

var obj = { a: 1, b: 2 };
print('delete ' + delete obj.a + ' ' + ('a' in obj) + ' ' + obj.a);
print('delete missing ' + delete obj.zzz);
print('delete computed ' + delete obj['b'] + ' ' + ('b' in obj));
var arr = { 0: 'x', 1: 'y' };
print('delete elem ' + delete arr[1] + ' ' + (1 in arr) + ' ' + (0 in arr));
print('delete value ' + delete 5);

print('void ' + void 0 + ' ' + void 'x' + ' ' + (void 0 === undefined));
var sideEffect = 0;
void (sideEffect = 3);
print('void side ' + sideEffect);

var proto = { inherited: true };
function Child() {}
Child.prototype = proto;
var child = new Child();
child.own = 1;
print('in ' + ('own' in child) + ' ' + ('inherited' in child) + ' ' + ('none' in child));
print('in number key ' + (1 in { 1: 'x' }) + ' ' + ('1' in { 1: 'x' }));
try {
  print('x' in 'string');
} catch (e) {
  print('in primitive ' + e.name);
}

function Animal() {}
function Dog() {}
function DogProto() {}
DogProto.prototype = Animal.prototype;
Dog.prototype = new DogProto();
var d = new Dog();
print('instanceof ' + (d instanceof Dog) + ' ' + (d instanceof Animal) +
  ' ' + ({} instanceof Dog) + ' ' + (new Animal() instanceof Dog));
print('instanceof prim ' + (1 instanceof Animal) + ' ' + ('s' instanceof Dog));
try {
  print({} instanceof {});
} catch (e) {
  print('instanceof non-callable ' + e.name);
}

var i = 5;
var a = i++;
var b = ++i;
var c = i--;
var dd = --i;
print('update ' + a + ' ' + b + ' ' + c + ' ' + dd + ' ' + i);
var s = '5';
s++;
print('update str ' + s + ' ' + typeof s);
var nn = null;
nn++;
var un;
un++;
print('update null ' + nn + ' undef ' + un);
var o = { p: 1 };
o.p++;
++o['p'];
print('update prop ' + o.p);
var post = { v: '7' };
var old = post.v++;
print('postfix returns number ' + old + ' ' + typeof old + ' ' + post.v);

print('unary ' + (+'3') + ' ' + (-'3') + ' ' + (+true) + ' ' + (-null) +
  ' ' + (+undefined) + ' ' + (-' 8 '));
print('neg zero ' + (1 / -0) + ' ' + (1 / -(0)) + ' ' + (1 / +(-0)));

print('exp ' + 2 ** 10 + ' ' + 2 ** -1 + ' ' + (-2) ** 3 + ' ' + 2 ** 3 ** 2);
print('exp nan ' + 1 ** NaN + ' ' + NaN ** 0);

print('rel ' + (1 < 2) + ' ' + (2 <= 2) + ' ' + (3 > 4) + ' ' + (4 >= 4));
print('rel str ' + ('a' < 'b') + ' ' + ('B' < 'a') + ' ' + ('abc' < 'abd') + ' ' + ('' < 'a'));
print('rel mixed ' + ('10' > 9) + ' ' + ('abc' < 1) + ' ' + (null >= 0) + ' ' + (undefined < 1));
print('rel nan ' + (NaN < 1) + ' ' + (NaN >= NaN) + ' ' + (1 > NaN));
print('rel bool ' + (true > false) + ' ' + (true >= 1));
print('rel inf ' + (Infinity > 1e308) + ' ' + (-Infinity < -1e308));

print('eq ' + (0 === -0) + ' ' + ('1' == 1) + ' ' + (null == 0) + ' ' +
  (undefined == null) + ' ' + ('' == 0) + ' ' + ('0' == false) + ' ' + (null == false));
print('neq ' + (1 !== '1') + ' ' + (NaN != NaN) + ' ' + ({} != {}));
var same = {};
print('identity ' + (same === same) + ' ' + (same == same));
