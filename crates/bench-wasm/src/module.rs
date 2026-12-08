//! The module: its sections, types and indices around the function bodies.

use std::collections::HashMap;

use bench_lir::verify::verify;
use bench_lir::{Func, FuncId, Import, Program, ScalarTy, Stmt};

use crate::code::{Ctx, function_body};
use crate::leb;
use crate::opcodes::val_type;
use crate::{BLOCK, ENV, EncodeError, MEMORY, Names, RT_BEAT, Strip};

const MAGIC_AND_VERSION: [u8; 8] = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
const SECTION_TYPE: u8 = 1;
const SECTION_IMPORT: u8 = 2;
const SECTION_FUNCTION: u8 = 3;
const SECTION_EXPORT: u8 = 7;
const SECTION_CODE: u8 = 10;
const SECTION_CUSTOM: u8 = 0;
const NAME_SUBSECTION_FUNCTIONS: u8 = 1;
const FUNC_TYPE: u8 = 0x60;
const KIND_FUNC: u8 = 0x00;
const KIND_MEMORY: u8 = 0x02;
const KIND_GLOBAL: u8 = 0x03;

/// The function types of a module, one entry per distinct signature.
#[derive(Default)]
struct Types {
    index: HashMap<(Vec<u8>, Vec<u8>), u32>,
    list: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Types {
    fn of(&mut self, params: Vec<u8>, results: Vec<u8>) -> u32 {
        let key = (params, results);
        if let Some(i) = self.index.get(&key) {
            return *i;
        }
        let i = self.list.len() as u32;
        self.list.push(key.clone());
        self.index.insert(key, i);
        i
    }
}

fn types_of(tys: &[ScalarTy]) -> Vec<u8> {
    tys.iter().map(|t| val_type(*t)).collect()
}

fn func_sig(f: &Func) -> (Vec<u8>, Vec<u8>) {
    let mut results = Vec::new();
    if f.status {
        results.push(val_type(ScalarTy::I32));
    }
    results.extend(types_of(&f.results));
    (types_of(f.param_tys()), results)
}

fn write_name(out: &mut Vec<u8>, s: &str) {
    leb::write_u(out, s.len() as u64);
    out.extend(s.as_bytes());
}

fn write_vec(out: &mut Vec<u8>, count: usize, items: &[u8]) {
    leb::write_u(out, count as u64);
    out.extend(items);
}

fn section(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    leb::write_u(out, body.len() as u64);
    out.extend(body);
}

fn import_entry(out: &mut Vec<u8>, i: &Import, ty: u32) {
    write_name(out, &i.module);
    write_name(out, &i.name);
    out.push(KIND_FUNC);
    leb::write_u(out, u64::from(ty));
}

pub fn encode(prog: &Program, entries: &[FuncId], strip: Strip, names: Names) -> Result<Vec<u8>, EncodeError> {
    let findings = verify(prog);
    if !findings.is_empty() {
        return Err(EncodeError::Unverified(findings));
    }
    let mut seen: Vec<&str> = Vec::new();
    for e in entries {
        let Some(f) = prog.func(*e) else {
            return Err(EncodeError::BadEntry(*e));
        };
        if seen.contains(&f.name.as_str()) {
            return Err(EncodeError::DuplicateExport(f.name.clone()));
        }
        seen.push(&f.name);
    }

    let mut types = Types::default();
    let func_types: Vec<u32> = prog
        .funcs
        .iter()
        .map(|f| {
            let (p, r) = func_sig(f);
            types.of(p, r)
        })
        .collect();
    let import_types: Vec<u32> = prog
        .imports
        .iter()
        .map(|i| {
            // A status import returns its status first, as a status function does.
            let mut results = Vec::new();
            if i.status {
                results.push(val_type(ScalarTy::I32));
            }
            results.extend(types_of(&i.results));
            types.of(types_of(&i.params), results)
        })
        .collect();
    // The heartbeat, last of the function imports, in a module that ticks: a tick calls it (`Ctx::beat`).
    let ticks = !strip.charges
        && prog
            .funcs
            .iter()
            .any(|f| f.blocks.iter().flatten().any(|s| matches!(s, Stmt::Tick(_))));
    let beat = Import {
        module: ENV.into(),
        name: RT_BEAT.into(),
        params: vec![],
        results: vec![],
        status: false,
    };
    let beat_type = ticks.then(|| types.of(vec![], vec![]));

    let mut out = MAGIC_AND_VERSION.to_vec();

    if !types.list.is_empty() {
        let mut body = Vec::new();
        for (params, results) in &types.list {
            body.push(FUNC_TYPE);
            write_vec(&mut body, params.len(), params);
            write_vec(&mut body, results.len(), results);
        }
        let mut s = Vec::new();
        write_vec(&mut s, types.list.len(), &body);
        section(&mut out, SECTION_TYPE, &s);
    }

    // Imports: the core's memory (no minimum: the core's is whatever it is), the run block's
    // address, then the program's functions.
    let mut body = Vec::new();
    write_name(&mut body, ENV);
    write_name(&mut body, MEMORY);
    body.extend([KIND_MEMORY, 0x00, 0x00]);
    write_name(&mut body, ENV);
    write_name(&mut body, BLOCK);
    body.extend([KIND_GLOBAL, val_type(ScalarTy::I32), 0x00]);
    for (i, ty) in prog.imports.iter().zip(&import_types) {
        import_entry(&mut body, i, *ty);
    }
    if let Some(ty) = beat_type {
        import_entry(&mut body, &beat, ty);
    }
    let mut s = Vec::new();
    write_vec(&mut s, 2 + usize::from(ticks) + prog.imports.len(), &body);
    section(&mut out, SECTION_IMPORT, &s);

    if !prog.funcs.is_empty() {
        let mut body = Vec::new();
        for t in &func_types {
            leb::write_u(&mut body, u64::from(*t));
        }
        let mut s = Vec::new();
        write_vec(&mut s, func_types.len(), &body);
        section(&mut out, SECTION_FUNCTION, &s);
    }

    let func_imports = prog.imports.len() as u32 + u32::from(ticks);
    if !entries.is_empty() {
        let mut body = Vec::new();
        for e in entries {
            let name = prog.func(*e).map_or("", |f| f.name.as_str());
            write_name(&mut body, name);
            body.push(KIND_FUNC);
            leb::write_u(&mut body, u64::from(func_imports + e.0));
        }
        let mut s = Vec::new();
        write_vec(&mut s, entries.len(), &body);
        section(&mut out, SECTION_EXPORT, &s);
    }

    if !prog.funcs.is_empty() {
        let ctx = Ctx {
            prog,
            func_imports,
            beat: prog.imports.len() as u32,
            strip,
        };
        let mut body = Vec::new();
        for f in &prog.funcs {
            let code = function_body(&ctx, f)?;
            leb::write_u(&mut body, code.len() as u64);
            body.extend(code);
        }
        let mut s = Vec::new();
        write_vec(&mut s, prog.funcs.len(), &body);
        section(&mut out, SECTION_CODE, &s);
    }

    // The name section goes last, after the code, as the format orders it. Imports are functions
    // too, so the program's own start after them.
    if names == Names::Functions && !prog.funcs.is_empty() {
        let mut map = Vec::new();
        leb::write_u(&mut map, prog.funcs.len() as u64);
        for (i, f) in prog.funcs.iter().enumerate() {
            leb::write_u(&mut map, u64::from(func_imports) + i as u64);
            write_name(&mut map, &f.name);
        }
        let mut s = Vec::new();
        write_name(&mut s, "name");
        s.push(NAME_SUBSECTION_FUNCTIONS);
        leb::write_u(&mut s, map.len() as u64);
        s.extend(map);
        section(&mut out, SECTION_CUSTOM, &s);
    }
    Ok(out)
}
