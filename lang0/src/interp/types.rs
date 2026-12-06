//! Runtime checks of written type annotations (X013).

use super::*;

pub enum Mismatch {
    /// A big integer asked to become a float beyond the float range: X004.
    Overflow,
    No,
    /// The annotation names a type that does not exist.
    Unknown(String, Span),
}

pub fn type_to_string(t: &TypeExpr) -> String {
    if t.args.is_empty() {
        t.name.name.clone()
    } else {
        format!("{}[{}]", t.name.name, t.args.iter().map(type_to_string).collect::<Vec<_>>().join("، "))
    }
}

impl<'a> Interp<'a> {
    /// Checks `v` against the annotation `ty` (converting صحيح to عشري where asked) or raises X013.
    pub fn coerce(&mut self, v: Value, ty: &TypeExpr, what: &str, span: Span) -> R<Value> {
        match self.coerce_inner(&v, ty) {
            Ok(None) => Ok(v),
            Ok(Some(n)) => Ok(n),
            Err(Mismatch::No) => Err(self.x013(span, what, &v, ty).into()),
            Err(Mismatch::Overflow) => Err(self.x004(span).into()),
            Err(Mismatch::Unknown(name, sp)) => Err(self.x001_type(&name, sp).into()),
        }
    }

    /// `Ok(None)`: fits unchanged; `Ok(Some(v))`: fits after conversion.
    fn coerce_inner(&self, v: &Value, ty: &TypeExpr) -> Result<Option<Value>, Mismatch> {
        let name = ty.name.name.as_str();
        match name {
            wp!(type.any) => Ok(None),
            wp!(type.int) => match v {
                Value::Int(_) | Value::Big(_) => Ok(None),
                _ => Err(Mismatch::No),
            },
            wp!(type.float) => match v {
                Value::Float(_) => Ok(None),
                Value::Int(_) | Value::Big(_) => match crate::num::value_to_f64(v) {
                    Ok(f) => Ok(Some(Value::Float(f))),
                    Err(_) => Err(Mismatch::Overflow),
                },
                _ => Err(Mismatch::No),
            },
            wp!(type.text) => match v {
                Value::Str(_) => Ok(None),
                _ => Err(Mismatch::No),
            },
            wp!(type.bool) => match v {
                Value::Bool(_) => Ok(None),
                _ => Err(Mismatch::No),
            },
            wp!(type.unit) => match v {
                Value::Unit => Ok(None),
                _ => Err(Mismatch::No),
            },
            wp!(type.func) => match v {
                Value::Func(_) | Value::Builtin(_) | Value::EnumCtor(..) => Ok(None),
                _ => Err(Mismatch::No),
            },
            wp!(type.list) => {
                let Value::List(items) = v else { return Err(Mismatch::No) };
                let Some(et) = ty.args.first() else { return Ok(None) };
                let mut changed: Option<Vec<Value>> = None;
                for (i, x) in items.iter().enumerate() {
                    match self.coerce_inner(x, et)? {
                        None => {
                            if let Some(c) = changed.as_mut() {
                                c.push(x.clone());
                            }
                        }
                        Some(n) => {
                            let c = changed.get_or_insert_with(|| items[..i].to_vec());
                            c.push(n);
                        }
                    }
                }
                Ok(changed.map(Value::list))
            }
            wp!(type.dict) => {
                let Value::Dict(d) = v else { return Err(Mismatch::No) };
                if let Some(kt) = ty.args.first() {
                    for k in d.keys() {
                        self.coerce_inner(&k.to_value(), kt)?;
                    }
                }
                let Some(vt) = ty.args.get(1) else { return Ok(None) };
                let mut changed: Option<crate::seq::Dict> = None;
                for (i, (k, x)) in d.iter().enumerate() {
                    match self.coerce_inner(x, vt)? {
                        None => {
                            if let Some(c) = changed.as_mut() {
                                c.insert(k.clone(), x.clone());
                            }
                        }
                        Some(n) => {
                            let c = changed.get_or_insert_with(|| d.iter().take(i).map(|(k, v)| (k.clone(), v.clone())).collect());
                            c.insert(k.clone(), n);
                        }
                    }
                }
                Ok(changed.map(|m| Value::Dict(Rc::new(m))))
            }
            wp!(type.result) | wp!(type.option) => {
                let Value::Enum(ev) = v else { return Err(Mismatch::No) };
                if !ev.info.builtin || ev.info.name != name {
                    return Err(Mismatch::No);
                }
                if ev.idx == 0 {
                    if let Some(t) = ty.args.first() {
                        if let Some(n) = self.coerce_inner(&ev.payload[0], t)? {
                            return Ok(Some(Value::Enum(Rc::new(EnumVal {
                                info: ev.info.clone(),
                                idx: 0,
                                payload: vec![n],
                            }))));
                        }
                    }
                }
                Ok(None)
            }
            wp!(type.error) => match v {
                Value::Struct(s) if s.ty.name == ERROR_TYPE => Ok(None),
                _ => Err(Mismatch::No),
            },
            _ => match self.lookup(name) {
                Some(Value::TypeCtor(info)) => match v {
                    Value::Struct(s) if s.ty.name == info.name => Ok(None),
                    _ => Err(Mismatch::No),
                },
                Some(Value::EnumType(info)) => match v {
                    Value::Enum(e) if e.info.name == info.name => Ok(None),
                    _ => Err(Mismatch::No),
                },
                _ => Err(Mismatch::Unknown(name.to_string(), ty.name.span)),
            },
        }
    }
}
