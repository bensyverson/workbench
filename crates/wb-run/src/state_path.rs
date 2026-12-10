//! The key path `wb run`'s `expect state=` reads at, over the state as JSON: `<field>`, `<record>.<field>`,
//! `<list>[<i>]`.

use wb_base::Value;

/// The value at a key path of `state`, or `None` when the path names nothing there: a field of a record by
/// `.<field>`, an item of a list by `[<i>]` (a whole number in range). Anything else — an empty path, a field that
/// is not there, an index into a record, a bracket that is not a whole number — reads nothing.
pub fn state_at(state: &Value, path: &str) -> Option<Value> {
    let mut here = state;
    let mut rest = path;
    while !rest.is_empty() {
        // one step: the name up to the next `.` or `[`, then an optional `[<i>]`
        let cut = rest.find(['.', '[']).unwrap_or(rest.len());
        let (name, after) = rest.split_at(cut);
        if name.is_empty() {
            return None;
        }
        here = match here {
            Value::Object(fields) => fields.get(name)?,
            _ => return None,
        };
        let mut after = after;
        if let Some(item) = after.strip_prefix('[') {
            let end = item.find(']')?;
            let (index, tail) = item.split_at(end);
            let i: usize = index.parse().ok()?;
            here = here.as_array()?.get(i)?;
            after = tail.strip_prefix(']')?;
        }
        rest = match after.strip_prefix('.') {
            Some(tail) => tail,
            None if after.is_empty() => return Some(here.clone()),
            None => return None,
        };
    }
    None
}
