//! Without the cargo feature `python` (default build, browser): the Python bridge builtins exist
//! only to say clearly that they need the desktop version, instead of a raw X001 "unknown name".

use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub static PYTHON_STUBS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.python.import), f: stub },
    BuiltinFn { name: wn!(lib.python.call), f: stub_generic },
    BuiltinFn { name: w!(lib.python.attr), f: stub_generic },
];

fn stub(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let lib = match a.pos.first() {
        Some(Value::Str(s)) => s.to_string(),
        _ => w!(lib.python.import).to_string(),
    };
    Err(it.x023_desktop_only(span, &lib).into())
}

fn stub_generic(it: &mut Interp<'_>, _a: Args, span: Span) -> R<Value> {
    Err(it.x023_desktop_only(span, w!(lib.python.import)).into())
}
