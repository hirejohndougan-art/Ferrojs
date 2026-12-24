//! What destructuring needs besides iteration (task 1.12c, D-126): an
//! array pattern's rest element, ToPropertyKey for computed keys next to
//! an object rest property, and CopyDataProperties for that property.

use ferrojs_bytecode::Completion;
use ferrojs_value::{HeapRef, Kind, Value};

use super::props;
use crate::interp::Interp;

impl Interp<'_, '_> {
    /// An array pattern's rest element (§8.6.2 BindingRestElement /
    /// §13.15.5.5 AssignmentRestElement): a new array of the values the
    /// record (`iterator`, `next`) still gives; none if `finished`.
    pub(crate) fn iterator_rest(
        &mut self,
        iterator: Value,
        next: Value,
        finished: bool,
    ) -> Completion {
        let mark = self.temps_mark();
        let r = (|| {
            // Step 2. Let A be ! ArrayCreate(0).
            let a = self.new_array(0)?;
            self.push_temp(a)?;
            if finished {
                return Ok(a);
            }
            // Step 4. Repeat: IteratorStepValue until done, each value
            // appended (CreateDataPropertyOrThrow at n).
            let mut step = 0u32;
            while let Some(v) = self.iterator_step_value(iterator, next)? {
                self.poll(step)?;
                step = step.wrapping_add(1);
                self.array_push(a, v)?;
            }
            Ok(a)
        })();
        self.pop_temps(mark);
        r
    }

    /// ToPropertyKey(`v`) (§7.1.19) as a value: a symbol, a non-negative
    /// int32 (an index), or a string. Nothing is interned: a computed key
    /// that is only looked up must not become an atom.
    pub(crate) fn property_key_of(&mut self, v: Value) -> Completion {
        if v.as_int32().is_some_and(|i| i >= 0) || v.is_string() {
            return Ok(v);
        }
        let mark = self.temps_mark();
        let r = (|| {
            // Step 1. Let key be ? ToPrimitive(argument, string).
            let key = props::to_primitive(self, v, props::Hint::String)?;
            // Step 2. If key is a Symbol, return key.
            if crate::symbol::of_value(self.s.nogc(), key).is_some() || key.is_string() {
                return Ok(key);
            }
            // Step 3. Return ! ToString(key).
            let units = props::to_string(self, key)?;
            self.make_string(&units)
        })();
        self.pop_temps(mark);
        r
    }

    /// CopyDataProperties(target, `src`, excludedItems) (§7.3.25) onto a
    /// new ordinary object, the excluded keys being the elements of array
    /// `excluded` (strings, symbols and indices, from [`Self::property_key_of`]
    /// or the pattern's literal keys).
    pub(crate) fn copy_data_properties(&mut self, src: Value, excluded: Value) -> Completion {
        let mark = self.temps_mark();
        let r = self.copy_data_properties_inner(src, excluded);
        self.pop_temps(mark);
        r
    }

    fn copy_data_properties_inner(&mut self, src: Value, excluded: Value) -> Completion {
        // The rest object: OrdinaryObjectCreate(%Object.prototype%).
        let proto = Value::object(HeapRef(
            self.intrinsics.object_prototype.get(self.s.nogc()).offset(),
        ));
        let target = props::new_object(self, proto)?;
        props::keep(self, target)?;
        // Step 1. If source is undefined or null, return target.
        // Step 2. Let from be ! ToObject(source): numbers, booleans and
        // symbols have wrappers without own properties; a string's has
        // its characters.
        let src = match src.kind() {
            Kind::Object(_) => src,
            Kind::String(_) => {
                let o = props::to_object(self, src)?;
                props::keep(self, o)?;
                o
            }
            _ => return Ok(target),
        };
        props::check_reflection(self, src, None)?;
        let mut skip = Vec::new();
        let count = super::iterator::length_of_array_like(self, excluded)?;
        for i in 0..count as u32 {
            let k = self.get_index(excluded, i)?;
            // A string no atom exists for is no object's key: nothing to
            // skip (and nothing interned).
            if let Some(k) = props::to_lookup_key(self, k)?.key {
                skip.push(k);
            }
        }
        // Step 3. Let keys be ? from.[[OwnPropertyKeys]]().
        let keys = props::own_property_keys(self, src);
        props::keep_keys(self, &keys)?;
        // Step 4. For each element nextKey of keys:
        for k in keys {
            // Step 4.a-b. Unless nextKey is excluded:
            if skip.contains(&k) {
                continue;
            }
            // Step 4.c.i. Let desc be ? from.[[GetOwnProperty]](nextKey).
            let Some((_, attrs)) = props::get_own_property(self, src, k) else {
                continue;
            };
            // Step 4.c.ii. If desc is not undefined and desc.[[Enumerable]]
            // is true:
            if !attrs.contains(crate::shape::Attrs::ENUMERABLE) {
                continue;
            }
            // Step 4.c.ii.1. Let propValue be ? Get(from, nextKey).
            let v = props::get(self, src, k, src)?;
            props::keep(self, v)?;
            // Step 4.c.ii.2. ! CreateDataPropertyOrThrow(target, nextKey,
            // propValue).
            props::create_data_property_or_throw(self, target, k, v)?;
        }
        // Step 5. Return target.
        Ok(target)
    }
}
