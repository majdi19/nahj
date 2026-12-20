//! Python bridge (feature `python`, off by default): embeds CPython through PyO3.
//! `بايثون "math"` imports a module, `نادِ "sqrt" من م مع 16` calls an attribute,
//! `خاصية "pi" من م` reads one. All three return `نتيجة`: a Python exception becomes
//! `فشل "ValueError: ..."`, so `حاول` / `عند الفشل` work. Scalars, lists, tuples and
//! dicts are converted by value in both directions; every other Python object stays
//! an opaque, shared reference (`Value::Python`).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use crate::seq::Dict;
use pyo3::prelude::*;
use pyo3::IntoPyObjectExt;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

use super::{bad_arg, sig};
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub static PYTHON_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.python.import), f: f_import },
    BuiltinFn { name: wn!(lib.python.call), f: f_call },
    BuiltinFn { name: w!(lib.python.attr), f: f_attr },
];

/// Display text of an opaque object: `<كائن بايثون TYPE>`.
pub fn describe(obj: &Py<PyAny>) -> String {
    let name = catch_unwind(AssertUnwindSafe(|| {
        Python::attach(|py| obj.bind(py).get_type().name().map(|n| n.to_string()).unwrap_or_else(|_| "?".into()))
    }))
    .unwrap_or_else(|_| "?".into());
    format!("<كائن بايثون {name}>")
}

pub fn same_object(a: &Py<PyAny>, b: &Py<PyAny>) -> bool {
    a.as_ptr() == b.as_ptr()
}

fn err_text(py: Python<'_>, e: &PyErr) -> String {
    let ty = e.get_type(py).name().map(|n| n.to_string()).unwrap_or_else(|_| "Exception".into());
    let msg = e.value(py).str().map(|s| s.to_string()).unwrap_or_default();
    if msg.is_empty() {
        ty
    } else {
        format!("{ty}: {msg}")
    }
}

fn to_py<'py>(py: Python<'py>, v: &Value) -> Result<Bound<'py, PyAny>, String> {
    let e = |e: PyErr| err_text(py, &e);
    match v {
        Value::Unit => Ok(py.None().into_bound(py)),
        Value::Bool(b) => Ok(PyBool::new(py, *b).to_owned().into_any()),
        Value::Int(i) => i.into_bound_py_any(py).map_err(e),
        // a big integer crosses as raw bytes (no text conversion: Python's 4300-digit limit does not apply)
        Value::Big(b) => {
            let kw = PyDict::new(py);
            kw.set_item("signed", true).map_err(e)?;
            py.get_type::<PyInt>().call_method("from_bytes", (PyBytes::new(py, &b.to_signed_bytes_le()), "little"), Some(&kw)).map_err(e)
        }
        Value::Float(f) => f.into_bound_py_any(py).map_err(e),
        Value::Str(s) => Ok(PyString::new(py, s).into_any()),
        Value::List(l) => {
            let items = l.iter().map(|x| to_py(py, x)).collect::<Result<Vec<_>, _>>()?;
            Ok(PyList::new(py, items).map_err(e)?.into_any())
        }
        Value::Dict(d) => {
            let out = PyDict::new(py);
            for (k, x) in d.iter() {
                out.set_item(to_py(py, &k.to_value())?, to_py(py, x)?).map_err(e)?;
            }
            Ok(out.into_any())
        }
        // لا شيء -> None, بعض x -> x
        Value::Enum(en) if en.info.builtin && en.info.name == OPTION_TYPE => match en.payload.first() {
            Some(x) => to_py(py, x),
            None => Ok(py.None().into_bound(py)),
        },
        Value::Python(o) => Ok(o.bind(py).clone()),
        other => Err(format!("لا يمكن تحويل قيمة من نوع {} إلى بايثون. استخدم عددًا أو نصًا أو قيمة منطقية أو قائمة أو قاموسًا.", other.type_name())),
    }
}

/// A Python int beyond i64, as a Nahj integer; `None` when it is over the size limit.
fn big_from_py(obj: &Bound<'_, PyAny>) -> Option<Value> {
    let bits = obj.call_method0("bit_length").ok()?.extract::<u64>().ok()?;
    if bits > crate::num::MAX_BITS {
        return None;
    }
    let kw = PyDict::new(obj.py());
    kw.set_item("signed", true).ok()?;
    let bytes: Vec<u8> = obj.call_method("to_bytes", (bits / 8 + 1, "little"), Some(&kw)).ok()?.extract().ok()?;
    Some(Value::from_big(num_bigint::BigInt::from_signed_bytes_le(&bytes)))
}

/// أقصى عمق لتحويل الحاويات: أبعد منه يبقى الكائن مبهمًا بدل أن يفيض المكدس.
const MAX_PY_DEPTH: usize = 200;

fn from_py(it: &Interp<'_>, obj: Bound<'_, PyAny>) -> Value {
    from_py_in(it, obj, &mut Vec::new())
}

/// `open` عناوين الحاويات قيد التحويل: دورة (قائمة تحوي نفسها) أو عمق زائد يُبقي الكائن مبهمًا.
fn from_py_in(it: &Interp<'_>, obj: Bound<'_, PyAny>, open: &mut Vec<usize>) -> Value {
    let opaque = |o: Bound<'_, PyAny>| Value::Python(Rc::new(o.unbind()));
    if obj.is_none() {
        return it.make_none();
    }
    if obj.cast::<PyBool>().is_ok() {
        return Value::Bool(obj.is_truthy().unwrap_or(false));
    }
    if obj.cast::<PyInt>().is_ok() {
        return match obj.extract::<i64>() {
            Ok(i) => Value::Int(i),
            // beyond i64: a big integer of Nahj (it stops being an opaque object), unless it is over the size limit
            Err(_) => match big_from_py(&obj) {
                Some(v) => v,
                None => opaque(obj),
            },
        };
    }
    if obj.cast::<PyFloat>().is_ok() {
        if let Ok(f) = obj.extract::<f64>() {
            return Value::Float(f);
        }
    }
    if let Ok(s) = obj.cast::<PyString>() {
        if let Ok(s) = s.to_str() {
            return Value::str(s);
        }
    }
    let is_container = obj.cast::<PyList>().is_ok() || obj.cast::<PyTuple>().is_ok() || obj.cast::<PyDict>().is_ok();
    if is_container {
        let addr = obj.as_ptr() as usize;
        if open.len() >= MAX_PY_DEPTH || open.contains(&addr) {
            return opaque(obj);
        }
        open.push(addr);
        let r = from_py_container(it, &obj, open);
        open.pop();
        return r.unwrap_or_else(|| opaque(obj));
    }
    // NumPy scalars (np.int64, np.float64...) are not int/float subclasses: unwrap via `.item()`.
    let is_np_scalar = obj
        .get_type()
        .getattr("__module__")
        .and_then(|m| m.extract::<String>())
        .map_or(false, |m| m == "numpy")
        && obj.getattr("ndim").and_then(|n| n.extract::<i64>()).map_or(false, |n| n == 0);
    if is_np_scalar {
        if let Ok(x) = obj.call_method0("item") {
            return from_py_in(it, x, open);
        }
    }
    opaque(obj)
}

/// قائمة أو صف أو قاموس؛ `None` إن احتوى القاموس مفاتيح لا نحملها (يبقى مبهمًا).
fn from_py_container(it: &Interp<'_>, obj: &Bound<'_, PyAny>, open: &mut Vec<usize>) -> Option<Value> {
    if let Ok(l) = obj.cast::<PyList>() {
        let mut v = Vec::new();
        for x in l.iter() {
            v.push(from_py_in(it, x, open));
        }
        return Some(Value::list(v));
    }
    if let Ok(t) = obj.cast::<PyTuple>() {
        let mut v = Vec::new();
        for x in t.iter() {
            v.push(from_py_in(it, x, open));
        }
        return Some(Value::list(v));
    }
    let d = obj.cast::<PyDict>().ok()?;
    let mut m = Dict::default();
    for (k, x) in d.iter() {
        let k = Key::from_value(&from_py_in(it, k, open))?;
        m.insert(k, from_py_in(it, x, open));
    }
    Some(Value::Dict(Rc::new(m)))
}

/// Runs `f` with the GIL; Python errors and Rust panics both come back as `Err(text)`.
fn with_py<T>(f: impl FnOnce(Python<'_>) -> Result<T, String>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(|| Python::attach(f))) {
        Ok(r) => r,
        Err(_) => Err("حدث عطل داخلي في الجسر بين نهج وبايثون، وليس في برنامجك. أبلغ عن هذا العطل مع البرنامج الذي شغّلته.".to_string()),
    }
}

fn finish(it: &Interp<'_>, r: Result<Value, String>) -> Value {
    match r {
        Ok(v) => it.wrap_success(v),
        Err(m) => it.make_failure(&m),
    }
}

fn name_arg(fname: &str, v: &Value, span: Span) -> R<String> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(bad_arg(fname, span, other, "اسم (نص)")),
    }
}

fn f_import(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.python.import), &a, (1, 1), &[], span)?;
    let name = name_arg(w!(lib.python.import), &a.pos[0], span)?;
    let r = with_py(|py| {
        py.import(name.as_str()).map(|m| Value::Python(Rc::new(m.into_any().unbind()))).map_err(|e| err_text(py, &e))
    });
    Ok(finish(it, r))
}

fn f_attr(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.python.attr), &a, (1, 1), &[(wn!(kw.from), true)], span)?;
    let name = name_arg(w!(lib.python.attr), &a.pos[0], span)?;
    let Some(obj) = a.prep(wn!(kw.from)).and_then(|v| module_target(it, v)) else {
        return Err(bad_arg(w!(lib.python.attr), span, a.prep(wn!(kw.from)).unwrap_or(&Value::Unit), "كائن بايثون"));
    };
    let r = with_py(|py| match obj.bind(py).getattr(name.as_str()) {
        Ok(x) => Ok(from_py(it, x)),
        Err(e) => Err(err_text(py, &e)),
    });
    Ok(finish(it, r))
}

/// `نادِ "اسم" من كائن مع ...` calls an attribute; `نادِ كائن مع ...` calls the object itself.
fn f_call(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.python.call), &a, (1, 1), &[(wn!(kw.from), false), (wn!(kw.with), false)], span)?;
    let from = a.prep(wn!(kw.from));
    let mod_target = from.and_then(|v| module_target(it, v));
    let (target, attr): (Rc<Py<PyAny>>, Option<String>) = match (&a.pos[0], from) {
        (Value::Str(s), Some(_)) if mod_target.is_some() => (mod_target.unwrap(), Some(s.to_string())),
        (Value::Python(o), None) => (o.clone(), None),
        (_, Some(other)) if mod_target.is_none() => return Err(bad_arg(w!(lib.python.call), span, other, "كائن بايثون")),
        (other, _) => return Err(bad_arg(w!(lib.python.call), span, other, concat!("اسم (نص) مع «", w!(kw.from), "» كائن بايثون، أو كائن قابل للنداء"))),
    };
    let args: Vec<&Value> = a.preps.iter().filter(|(n, _)| n == wn!(kw.with)).map(|(_, v)| v).collect();
    let r = with_py(|py| {
        let mut py_args = Vec::with_capacity(args.len());
        for x in &args {
            py_args.push(to_py(py, x)?);
        }
        let tup = PyTuple::new(py, py_args).map_err(|e| err_text(py, &e))?;
        let obj = target.bind(py);
        let res = match &attr {
            Some(n) => obj.getattr(n.as_str()).and_then(|f| f.call1(tup)),
            None => obj.call1(tup),
        };
        match res {
            Ok(x) => Ok(from_py(it, x)),
            Err(e) => Err(err_text(py, &e)),
        }
    });
    Ok(finish(it, r))
}

// ---------------------------------------------------------------- Arabic name layer (pylib)

/// Imports a Python module by its path (`math`, `numpy`); the error is the Python message.
pub fn import_module(path: &str) -> Result<Rc<Py<PyAny>>, String> {
    with_py(|py| py.import(path).map(|m| Rc::new(m.into_any().unbind())).map_err(|e| err_text(py, &e)))
}

fn attr_path<'py>(obj: &Bound<'py, PyAny>, path: &str) -> PyResult<Bound<'py, PyAny>> {
    let mut cur = obj.clone();
    for part in path.split('.') {
        cur = cur.getattr(part)?;
    }
    Ok(cur)
}

/// Reads `module.path` (dotted paths allowed) and converts it to a نهج value.
pub fn read_member(it: &Interp<'_>, module: &Py<PyAny>, path: &str) -> Result<Value, String> {
    with_py(|py| match attr_path(module.bind(py), path) {
        Ok(x) => Ok(from_py(it, x)),
        Err(e) => Err(err_text(py, &e)),
    })
}

/// Calls `module.path(*args)`.
pub fn call_member(it: &Interp<'_>, module: &Py<PyAny>, path: &str, args: &[Value]) -> Result<Value, String> {
    with_py(|py| {
        let mut py_args = Vec::with_capacity(args.len());
        for x in args {
            py_args.push(to_py(py, x)?);
        }
        let tup = PyTuple::new(py, py_args).map_err(|e| err_text(py, &e))?;
        match attr_path(module.bind(py), path).and_then(|f| f.call1(tup)) {
            Ok(x) => Ok(from_py(it, x)),
            Err(e) => Err(err_text(py, &e)),
        }
    })
}

/// The Python module behind a value: an opaque module object, or a نهج module value
/// (e.g. the built-in `رياضيات`) whose name is an imported Arabic-layer library.
pub fn module_target(it: &Interp<'_>, v: &Value) -> Option<Rc<Py<PyAny>>> {
    match v {
        Value::Python(o) => Some(o.clone()),
        Value::Module(m) => it.py_used.iter().find(|u| u.module.has_name(&m.name)).and_then(|u| u.object().ok()),
        _ => None,
    }
}
