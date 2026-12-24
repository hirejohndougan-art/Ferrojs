//! Where the Phase 1 lanes meet (D-130): classes with arrows, `arguments`,
//! generators and destructuring, and arguments objects with the `Object`
//! and `Array` built-ins. Every case gives Node's result, with the heap
//! verifier on and again under GC stress.

use ferrojs_compiler::{compile_script_source, CompileError};
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::{Kind, Value};
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

// `node_results`; its case lists are run by `scripts.rs`.
#[allow(dead_code)]
mod node {
    include!("../../ferrojs-compiler/tests/common/script_cases.rs");
    pub fn results(cases: &[&[&str]]) -> Option<Vec<String>> {
        node_results(cases)
    }
}

fn vm(stress: bool) -> Vm {
    Vm::new(VmOptions {
        heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions { gc_stress: stress },
        stack_slots: 1 << 16,
    })
    .unwrap()
}

/// The same rendering as the Node.js side of the harness.
fn show(vm: &Vm, v: Value) -> String {
    if let Some(units) = vm.string_units(v) {
        let units: Vec<String> = units.iter().map(|u| format!("{u:x}")).collect();
        return format!("s:{}", units.join(","));
    }
    match v.kind() {
        Kind::Undefined => "undefined".into(),
        Kind::Null => "null".into(),
        Kind::Bool(b) => b.to_string(),
        Kind::Object(_) => "function".into(),
        _ => match v.as_number() {
            Some(d) if d.is_nan() => "NaN".into(),
            Some(d) => format!("n:{:016x}", d.to_bits()),
            None => format!("{v:?}"),
        },
    }
}

fn run(vm: &mut Vm, sources: &[&str]) -> String {
    for src in sources {
        let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let base = vm.stack_top();
        let out = vm.run_script(&f).expect("loads");
        assert_eq!(vm.stack_top(), base, "the stack unwinds after a run");
        match out {
            Outcome::Returned(_) => {}
            Outcome::Threw(v, _) => {
                return match vm.error_summary(v) {
                    Some((name, _)) => format!("throw:{name}"),
                    None => format!("throw:{}", show(vm, v)),
                }
            }
            other => return format!("{other:?}"),
        }
    }
    match vm.global("result") {
        Some(v) => show(vm, v),
        None => "no result".into(),
    }
}

fn match_node(cases: &[&[&str]]) {
    let Some(expected) = node::results(cases) else {
        eprintln!("node is not on the PATH; skipping the Node comparison");
        return;
    };
    assert_eq!(expected.len(), cases.len());
    for stress in [false, true] {
        for (case, want) in cases.iter().zip(&expected) {
            let got = run(&mut vm(stress), case);
            assert_eq!(&got, want, "{case:?} (gc stress: {stress})");
        }
    }
}

const CASES: &[&[&str]] = &[
    // derived arrow after
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A { constructor(){ super(); this.v=3; this.g = () => this.v; } } return new B().g(); })()); } catch (e) { result = e.name; }"#,
    ],
    // derived arrow before
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A { constructor(){ var g = () => this; g(); super(); } } new B(); })()); } catch (e) { result = e.name; }"#,
    ],
    // derived arrow made before
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A { constructor(){ var g = () => this; super(); this.ok = g() === this; } } return new B().ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // derived arrow fields
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A { f = 7; constructor(){ var g = () => this.f; super(); this.ok = g(); } } return new B().ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // method arrow
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(){this.v=1;} m(){ return [1,2].map(x => x + this.v).join(); } } return new A().m(); })()); } catch (e) { result = e.name; }"#,
    ],
    // base ctor arrow
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(){ this.v=1; this.g = () => () => this.v; } } return new A().g()(); })()); } catch (e) { result = e.name; }"#,
    ],
    // static block arrow
    &[
        r#"var result; try { result = String((function(){ class A{ static { var g = () => this; A.ok = g() === A; } } return A.ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // static block nested
    &[
        r#"var result; try { result = String((function(){ class A{ static { let z = 5; { let q = 2; var g = () => () => this.n + z + q; } this.n = 1; A.ok = g()(); } } return A.ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // computed key arrow
    &[
        r#"var result; try { result = String((function(){ class A{ [(() => this.k)()](){ return 'k'; } } return new A().zz(); }.bind({k:'zz'}))()); } catch (e) { result = e.name; }"#,
    ],
    // computed field key arrow
    &[
        r#"var result; try { result = String((function(){ class A{ [(() => this.k)()] = 4 } return new A().zz; }.bind({k:'zz'}))()); } catch (e) { result = e.name; }"#,
    ],
    // heritage arrow
    &[
        r#"var result; try { result = String((function(){ class A extends (() => this.C)() {} return new A().hi; }.bind({C: class { hi = 'hi' }}))()); } catch (e) { result = e.name; }"#,
    ],
    // args in ctor
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(a){ a = 9; this.r = arguments.length + ':' + arguments[0]; } } return new A(1,2,3).r; })()); } catch (e) { result = e.name; }"#,
    ],
    // args arrow in method
    &[
        r#"var result; try { result = String((function(){ class A{ m(a){ return (() => arguments[1])(); } } return new A().m(1,'b'); })()); } catch (e) { result = e.name; }"#,
    ],
    // gen method
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(){this.v=2;} *g(x){ yield this.v; yield x; return super.toString === Object.prototype.toString; } } var i = new A().g(5); return [i.next().value,i.next().value,i.next().value].join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // static gen
    &[
        r#"var result; try { result = String((function(){ class A{ static *g(){ yield 1; yield* [2,3]; } } return [...A.g()].join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // gen computed
    &[
        r#"var result; try { result = String((function(){ var k='q'; class A{ *[k](){ yield 1; } } return A.prototype.q.name + typeof A.prototype.q.prototype + [...new A().q()].join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // gen arrow this
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(){this.v=2;} *g(){ var f = () => this.v; yield f(); } } return new A().g().next().value; })()); } catch (e) { result = e.name; }"#,
    ],
    // gen new
    &[
        r#"var result; try { result = String((function(){ class A{ *g(){} } new (new A().g)(); })()); } catch (e) { result = e.name; }"#,
    ],
    // Symbol.iterator gen
    &[
        r#"var result; try { result = String((function(){ class A{ *[Symbol.iterator](){ yield 1; yield 2; } } var [a,b,c='d'] = new A(); return a+b+c; })()); } catch (e) { result = e.name; }"#,
    ],
    // destructure ctor
    &[
        r#"var result; try { result = String((function(){ class A{ constructor({x, y = x + 1}, [z]){ this.s = x+y+z; } } return new A({x:1},[5]).s; })()); } catch (e) { result = e.name; }"#,
    ],
    // destructure default class
    &[
        r#"var result; try { result = String((function(){ var {a = class {}} = {}; let [b = class {}] = []; return a.name + b.name; })()); } catch (e) { result = e.name; }"#,
    ],
    // destructure default class static name
    &[
        r#"var result; try { result = String((function(){ var {a = class { static name = 'n' }} = {}; return a.name; })()); } catch (e) { result = e.name; }"#,
    ],
    // destr inner name
    &[
        r#"var result; try { result = String((function(){ class A{ static f(){ [A] = [1]; } } A.f(); })()); } catch (e) { result = e.name; }"#,
    ],
    // destr this
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(){ ({a: this.a, b: [this.b]} = {a:1,b:[2]}); } } var o = new A(); return o.a + ',' + o.b; })()); } catch (e) { result = e.name; }"#,
    ],
    // spread str
    &[
        r#"var result; try { result = String((function(){ return [...'a\u{1F600}b'].length; })()); } catch (e) { result = e.name; }"#,
    ],
    // rest of str
    &[
        r#"var result; try { result = String((function(){ var {0:a, ...r} = 'xyz'; return a + JSON.stringify(r); })()); } catch (e) { result = e.name; }"#,
    ],
    // rest of String
    &[
        r#"var result; try { result = String((function(){ var {...r} = new String('xy'); return JSON.stringify(r); })()); } catch (e) { result = e.name; }"#,
    ],
    // str length
    &[
        r#"var result; try { result = String((function(){ var {length} = 'xyz'; return length; })()); } catch (e) { result = e.name; }"#,
    ],
    // spread args
    &[
        r#"var result; try { result = String((function(){ return Math.max(...(function(){ return arguments; })(1,5,3)); })()); } catch (e) { result = e.name; }"#,
    ],
    // array it num
    &[
        r#"var result; try { result = String((function(){ return [...Array.prototype.values.call('ab')].join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // arr entries
    &[
        r#"var result; try { result = String((function(){ return JSON.stringify([...['a','b'].entries()]); })()); } catch (e) { result = e.name; }"#,
    ],
    // it changed
    &[
        r#"var result; try { result = String((function(){ var o = Array.prototype[Symbol.iterator]; Array.prototype[Symbol.iterator] = function(){ var n=0; return { next(){ return {done: n++ > 1, value: n}; } }; }; try { return [...[7,8,9]].join(); } finally { Array.prototype[Symbol.iterator] = o; } })()); } catch (e) { result = e.name; }"#,
    ],
    // freeze args
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.freeze(arguments); a = 2; return arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // args methods
    &[
        r#"var result; try { result = String((function(){ return (function(a,b,c){ Array.prototype.reverse.call(arguments); return a+b+c; })('a','b','c'); })()); } catch (e) { result = e.name; }"#,
    ],
    // args sort
    &[
        r#"var result; try { result = String((function(){ return (function(a,b,c){ Array.prototype.sort.call(arguments); return a+b+c; })('c','b','a'); })()); } catch (e) { result = e.name; }"#,
    ],
    // args splice
    &[
        r#"var result; try { result = String((function(){ return (function(a,b,c){ Array.prototype.splice.call(arguments,0,1); return a+b+c+arguments.length; })('c','b','a'); })()); } catch (e) { result = e.name; }"#,
    ],
    // args toString
    &[
        r#"var result; try { result = String((function(){ return (function(a){ return Object.prototype.toString.call(arguments); })(1) + (function(){ 'use strict'; return Object.prototype.toString.call(arguments); })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // args json
    &[
        r#"var result; try { result = String((function(){ return (function(a){ return JSON.stringify(arguments); })(1,2); })()); } catch (e) { result = e.name; }"#,
    ],
    // bound gen
    &[
        r#"var result; try { result = String((function(){ function *g(a,b){ yield a; yield b; yield this.z; } return [...g.bind({z:3},1)(2)].join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // gen call
    &[
        r#"var result; try { result = String((function(){ function *g(){ yield this.z; } return g.call({z:3}).next().value; })()); } catch (e) { result = e.name; }"#,
    ],
    // gen tostr
    &[
        r#"var result; try { result = String((function(){ function *g(){} return Object.prototype.toString.call(g()) + Object.prototype.toString.call(g); })()); } catch (e) { result = e.name; }"#,
    ],
    // array it tostr
    &[
        r#"var result; try { result = String((function(){ return String([].values()); })()); } catch (e) { result = e.name; }"#,
    ],
    // promise in gen
    &[
        r#"var result; try { result = String((function(){ function *g(){ var x = yield Promise.resolve(1); return x; } var i = g(); return i.next().value instanceof Promise; })()); } catch (e) { result = e.name; }"#,
    ],
    // field arrow no this
    &[
        r#"var result; try { result = String((function(){ class A{ f = () => 5 } return new A().f(); })()); } catch (e) { result = e.name; }"#,
    ],
    // field fn
    &[
        r#"var result; try { result = String((function(){ class A{ f = function(){ return (() => this.q)(); }; q = 8 } return new A().f(); })()); } catch (e) { result = e.name; }"#,
    ],
    // field obj
    &[
        r#"var result; try { result = String((function(){ class A{ q = 8; o = { q: 9, m(){ return (() => this.q)(); } }; } return new A().o.m(); })()); } catch (e) { result = e.name; }"#,
    ],
    // ctor default arrow
    &[
        r#"var result; try { result = String((function(){ class A{ constructor(a = () => this){ this.ok = a() === this; } } return new A().ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // derived default arrow
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A{ constructor(a = () => this){ super(); this.ok = a() === this; } } return new B().ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // derived block super
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A{ constructor(){ let g; { let z = 1; g = () => [this, z]; super(); } this.ok = g()[0] === this; } } return new B().ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // nested class in arrow
    &[
        r#"var result; try { result = String((function(){ return (() => { class A { m(){ return (() => this === a)(); } } var a = new A(); return a.m() + '' + (this.w); })(); }.bind({w:1}))()); } catch (e) { result = e.name; }"#,
    ],
    // gen forEach closure
    &[
        r#"var result; try { result = String((function(){ function *g(a){ var s = 0; [1,2].forEach(x => { s += x * a; }); yield s; a = 5; yield arguments[0]; } var i = g(3); return i.next().value + ',' + i.next().value; })()); } catch (e) { result = e.name; }"#,
    ],
    // class in gen
    &[
        r#"var result; try { result = String((function(){ function *g(){ class A { [yield 'k'] = 3; } return Object.keys(new A()).join(); } var i = g(); i.next(); return i.next('zz').value; })()); } catch (e) { result = e.name; }"#,
    ],
    // class ext in gen
    &[
        r#"var result; try { result = String((function(){ function *g(){ class A extends (yield) { } return new A().p; } var i = g(); i.next(); return i.next(class { p = 6 }).value; })()); } catch (e) { result = e.name; }"#,
    ],
    // super prop in gen
    &[
        r#"var result; try { result = String((function(){ class P { get x(){ return this.y; } } class A extends P { *g(){ yield super.x; } } var a = new A(); a.y = 4; return a.g().next().value; })()); } catch (e) { result = e.name; }"#,
    ],
    // define nonwritable
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.defineProperty(arguments, '0', {writable: false}); a = 2; return arguments[0] + ':' + a; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // define value nonwritable
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.defineProperty(arguments, '0', {value: 5, writable: false}); var r = a; a = 2; return r + ':' + arguments[0] + ':' + a; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // define value
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.defineProperty(arguments, '0', {value: 5}); var r = a; a = 2; return r + ':' + arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // define nonconfig stays
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.defineProperty(arguments, '0', {configurable: false}); a = 2; var r = arguments[0]; arguments[0] = 3; return r + ':' + a; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // nonconfig then nonwritable
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.defineProperty(arguments, '0', {configurable: false}); Object.defineProperty(arguments, '0', {writable: false}); a = 2; return arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // seal args
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.seal(arguments); a = 2; return arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // freeze args closure
    &[
        r#"var result; try { result = String((function(){ return (function(a, b){ var g = () => a + b; a = {v: 'x', toString(){ return this.v; }}; Object.freeze(arguments); b = 'q'; return g() + arguments[1]; })(1, 2); })()); } catch (e) { result = e.name; }"#,
    ],
    // freeze strict args
    &[
        r#"var result; try { result = String((function(){ return (function(a){ 'use strict'; Object.freeze(arguments); a = 2; return arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // gen heavy frame
    &[
        r#"var result; try { result = String((function(){ class N { constructor(v, l, r){ this.v = v; this.l = l; this.r = r; } *walk(){ if (this.l) yield* this.l.walk(); yield this.v; if (this.r) yield* this.r.walk(); } } return [...new N(2, new N(1), new N(4, new N(3)))[ 'walk']()].join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // gen finally class
    &[
        r#"var result; try { result = String((function(){ var log = []; class R { *g(){ try { yield 1; yield 2; } finally { log.push(this.n); } } constructor(){ this.n = 'closed'; } } var [x] = new R().g(); return x + log.join(); })()); } catch (e) { result = e.name; }"#,
    ],
    // derived two arrows double super
    &[
        r#"var result; try { result = String((function(){ class A{} class B extends A{ constructor(){ super(); var g = () => this; try { super(); } catch (e) { this.e = e.name; } this.ok = g() === this; } } var b = new B(); return b.e + b.ok; })()); } catch (e) { result = e.name; }"#,
    ],
    // static arrow field after block
    &[
        r#"var result; try { result = String((function(){ class A { static { this.f = () => this.n; } static n = 6; } return A.f(); })()); } catch (e) { result = e.name; }"#,
    ],
    // class expr in params
    &[
        r#"var result; try { result = String((function(){ function f({k}, C = class { m(){ return k; } }){ return new C().m(); } return f({k: 'p'}); })()); } catch (e) { result = e.name; }"#,
    ],
    // args length in field ctor
    &[
        r#"var result; try { result = String((function(){ class A { x = 1; constructor(){ this.n = arguments.length + this.x; } } return new A(1, 2).n; })()); } catch (e) { result = e.name; }"#,
    ],
    // refused delete keeps the mapping
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.defineProperty(arguments, 0, {configurable: false}); var d = delete arguments[0]; a = 3; var r = arguments[0]; arguments[0] = 4; return d + ':' + r + ':' + a; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // sealed delete
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.seal(arguments); delete arguments[0]; a = 3; return arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
    // sealed pop
    &[
        r#"var result; try { result = String((function(){ return (function(a){ Object.seal(arguments); try { Array.prototype.pop.call(arguments); } catch (e) { var n = e.name; } a = 3; return n + arguments[0]; })(1); })()); } catch (e) { result = e.name; }"#,
    ],
];

#[test]
fn combined_features_match_node() {
    match_node(CASES);
}

#[test]
fn an_arrow_using_a_field_initializers_this_is_refused() {
    // Never the enclosing function's `this` by mistake.
    for src in [
        "class A { f = () => this; }",
        "function F() { return class { f = () => () => this; }; }",
        "function F() { var g = () => this; return class { static f = (() => this)(); }; }",
    ] {
        assert!(
            matches!(
                compile_script_source(src),
                Err(CompileError::Unsupported { .. })
            ),
            "{src}"
        );
    }
    // Other functions and static blocks in an initializer have their own.
    for src in [
        "class A { f = function () { return () => this; }; }",
        "class A { f = class { static { this.g = () => this; } }; }",
        "class A { f = { m() { return () => this; } }; }",
    ] {
        assert!(compile_script_source(src).is_ok(), "{src}");
    }
}
