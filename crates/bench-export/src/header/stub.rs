//! The stub that holds a header to compile: a library that defines every declared function (each
//! answers zero), and a main that includes the header twice, calls every function and reads every
//! member of every struct and every enum constant. Both are made from the header's own model, so a
//! declaration cannot be left untouched.

use super::Header;
use super::ctypes::{Proto, Touch};
use std::fmt::Write;

/// The two C files, and the header's file name they include.
#[derive(Clone, Debug)]
pub struct Stub {
    /// `<prefix>.h`: the include both files use.
    pub header_name: String,
    /// `<prefix>_stub.c`: defines every function.
    pub lib_c: String,
    /// `<prefix>_use.c`: the main.
    pub use_c: String,
}

impl Header {
    /// The stub library and main for this header.
    pub fn stub(&self) -> Stub {
        let name = format!("{}.h", self.prefix);
        Stub {
            lib_c: self.lib(&name),
            use_c: self.main(&name),
            header_name: name,
        }
    }

    fn lib(&self, name: &str) -> String {
        let mut s = format!(
            "/* The stub of {name}: every function answers zero. */\n#include \"{name}\"\n#include <string.h>\n\n"
        );
        for p in &self.protos {
            s.push_str(&definition(p));
            s.push('\n');
        }
        s
    }

    fn main(&self, name: &str) -> String {
        let mut s = format!(
            "/* Touches every declaration of {name}; included twice, so its guard must hold. */\n#include \"{name}\"\n#include \"{name}\"\n#include <string.h>\n\n"
        );
        let mut touchers = Vec::new();
        for (i, t) in self.touches.iter().enumerate() {
            if let Touch::Struct { ty, members } = t {
                let _ = writeln!(s, "static void touch_{i}(const {ty} *v) {{");
                for m in members {
                    let _ = writeln!(s, "  (void)v->{m};");
                }
                s.push_str("}\n\n");
                touchers.push((i, ty.clone()));
            }
        }
        let _ = writeln!(s, "int main(void) {{\n  {} *run = NULL;", self.run_ty);
        for m in &self.macros {
            let _ = writeln!(s, "  (void){m};");
        }
        for t in &self.touches {
            if let Touch::Enum { constants } = t {
                for c in constants {
                    let _ = writeln!(s, "  (void){c};");
                }
            }
        }
        for (i, ty) in &touchers {
            let _ = writeln!(
                s,
                "  {{\n    {ty} z;\n    memset(&z, 0, sizeof z);\n    touch_{i}(&z);\n  }}"
            );
        }
        for (n, p) in self.protos.iter().enumerate() {
            s.push_str(&self.call(n, p));
        }
        s.push_str("  return 0;\n}\n");
        s
    }

    /// One call of `p` with a zero for every argument.
    fn call(&self, n: usize, p: &Proto) -> String {
        let mut decls = String::new();
        let mut args = Vec::new();
        for (i, a) in p.params.iter().enumerate() {
            let t = a.ty.as_str();
            let arg = if t == format!("{} *", self.run_ty) || t == format!("const {} *", self.run_ty) {
                "run".to_string()
            } else if t == format!("{} **", self.run_ty) {
                "&run".to_string()
            } else if matches!(t, "void *" | "const wb_host *" | "const wb_options *") {
                "NULL".to_string()
            } else if t == "const char *" {
                "\"\"".to_string()
            } else {
                let base = t.trim_end_matches('*').trim().trim_start_matches("const ").to_string();
                let v = format!("a{n}_{i}");
                let _ = writeln!(decls, "    {base} {v};\n    memset(&{v}, 0, sizeof {v});");
                if t.ends_with('*') { format!("&{v}") } else { v }
            };
            args.push(arg);
        }
        format!("  {{\n{decls}    (void){}({});\n  }}\n", p.name, args.join(", "))
    }
}

/// A definition of `p` that answers zero.
fn definition(p: &Proto) -> String {
    let params: Vec<String> = p
        .params
        .iter()
        .map(|a| {
            if a.ty.ends_with('*') {
                format!("{}{}", a.ty, a.name)
            } else {
                format!("{} {}", a.ty, a.name)
            }
        })
        .collect();
    let mut body = String::new();
    for a in &p.params {
        let _ = writeln!(body, "  (void){};", a.name);
    }
    if p.ret == "wb_status" {
        body.push_str("  return WB_OK;\n");
    } else if p.ret.ends_with('*') {
        body.push_str("  return NULL;\n");
    } else {
        let _ = writeln!(
            body,
            "  {} stub_zero_;\n  memset(&stub_zero_, 0, sizeof stub_zero_);\n  return stub_zero_;",
            p.ret
        );
    }
    let sep = if p.ret.ends_with('*') { "" } else { " " };
    let params = if params.is_empty() {
        "void".to_string()
    } else {
        params.join(", ")
    };
    format!("{}{sep}{}({params}) {{\n{body}}}\n", p.ret, p.name)
}
