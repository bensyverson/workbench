//! The uniform word encoder: a captured value (a number, a vector, or a record, tuple, enum, union, optional or bounded
//! list of them) as the 32-bit words of its uniform, in the order [`bench_gpu::Module::leaves`] names them, and the
//! page's table rows for those leaves. The layout is bench-gpu's ([`StructKind`]); nothing here decides it.

use bench_gpu::{GType, Module, StructKind};
use bench_rt::Val;
use wb_abi::{GpuUniform, schema::gpu_type};

/// The rows of the page's uniform table for every leaf of the module's uniforms, in the order of its words.
pub fn table_rows(m: &Module) -> Vec<GpuUniform> {
    m.uniforms
        .iter()
        .flat_map(|u| m.leaves(u))
        .map(|l| GpuUniform {
            name: l.name,
            ty: match l.ty {
                GType::F32 | GType::Vec(_) => gpu_type::F32,
                GType::U32 => gpu_type::U32,
                _ => gpu_type::I32,
            },
            size: m.words_of(l.ty),
            len: 1,
        })
        .collect()
}

/// The words of `v` as a uniform of type `ty`, or why it cannot be one.
pub fn words(m: &Module, ty: GType, v: &Val) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    push(m, ty, v, &mut out)?;
    Ok(out)
}

fn push(m: &Module, ty: GType, v: &Val, out: &mut Vec<u32>) -> Result<(), String> {
    let bad = || format!("{} cannot be uploaded as {}", v.show(), m.show(ty));
    match (ty, v) {
        (GType::F32, Val::F64(x)) => out.push((*x as f32).to_bits()),
        (GType::I32, Val::Int(i)) => out.push(*i as i32 as u32),
        (GType::I32, Val::Enum(_, i)) => out.push(*i),
        (GType::U32, Val::Int(i)) => out.push(*i as u32),
        (GType::Bool, Val::Bool(b)) => out.push(u32::from(*b)),
        (GType::Vec(n), Val::VecF(k, a) | Val::Vec(k, a)) if n == *k => {
            out.extend(a[..n as usize].iter().map(|x| (*x as f32).to_bits()))
        }
        (GType::Struct(s), _) => {
            let def = m.structs.get(s.0 as usize).ok_or_else(bad)?;
            let field = |i: usize, x: &Val, out: &mut Vec<u32>| push(m, def.fields[i].ty, x, out);
            match (&def.kind, v) {
                (StructKind::Record, Val::Record(r)) | (StructKind::Record, Val::Param(_, r))
                    if r.fields.len() == def.fields.len() =>
                {
                    for (i, x) in r.fields.iter().enumerate() {
                        field(i, x, out)?;
                    }
                }
                (StructKind::Tuple, Val::Tuple(xs)) if xs.len() == def.fields.len() => {
                    for (i, x) in xs.iter().enumerate() {
                        field(i, x, out)?;
                    }
                }
                (StructKind::Optional, Val::None) => {
                    out.push(0);
                    out.extend(std::iter::repeat_n(0, m.words_of(def.fields[1].ty) as usize));
                }
                (StructKind::Optional, x) => {
                    out.push(1);
                    field(1, x, out)?;
                }
                (StructKind::Union { cases }, Val::Case(r)) => {
                    let slots = cases.get(r.index as usize).ok_or_else(bad)?;
                    out.push(r.index);
                    for (i, f) in def.fields.iter().enumerate().skip(1) {
                        match slots.iter().position(|s| *s == i) {
                            Some(j) => push(m, f.ty, r.fields.get(j).ok_or_else(bad)?, out)?,
                            None => out.extend(std::iter::repeat_n(0, m.words_of(f.ty) as usize)),
                        }
                    }
                }
                (StructKind::List, Val::List(xs)) => {
                    let GType::Array(a) = def.fields[1].ty else {
                        return Err(bad());
                    };
                    let arr = m.arrays.get(a.0 as usize).ok_or_else(bad)?;
                    if xs.len() > arr.len as usize {
                        return Err(format!(
                            "a list of {} items is held in {}, whose max is {}",
                            xs.len(),
                            m.show(ty),
                            arr.len
                        ));
                    }
                    out.push(xs.len() as u32);
                    for x in xs.iter() {
                        push(m, arr.elem, x, out)?;
                    }
                    let pad = (arr.len as usize - xs.len()) * m.words_of(arr.elem) as usize;
                    out.extend(std::iter::repeat_n(0, pad));
                }
                _ => return Err(bad()),
            }
        }
        _ => return Err(bad()),
    }
    Ok(())
}
