//! The thin layer holds no workbench vocabulary: every branch in `web/` is about the browser,
//! never about what a workbench is for (the migration plan, "The thin layer"). A review greps
//! for these words; so does this test.

use std::path::Path;

/// Words that name a workbench, a founding example or a domain. Lowercase; matched on word
/// boundaries of the whole file, case-insensitively.
const BANNED: &[&str] = &[
    "workbench",
    "optics",
    "optic",
    "lens",
    "lenses",
    "ray",
    "rays",
    "glass",
    "spot",
    "aperture",
    "focal",
    "dmg",
    "gameboy",
    "sprite",
    "cartridge",
    "shader",
    "fields",
    "particle",
    "particles",
    "tracer",
    "sensor",
    "camera",
    "spectrum",
    "game",
    "hud",
    "joypad",
    "palette",
];

/// Identifiers of the browser's WebGL2 API that carry a banned word, each allowed only as that exact
/// identifier: `gl.createShader` names the browser's own object, not a workbench's domain. A bare
/// banned word, or the same word inside any other identifier (`shaderCache`, `makeShader`), is still
/// refused.
const WEBGL_MEMBERS: &[&str] = &[
    "createShader",
    "shaderSource",
    "compileShader",
    "attachShader",
    "detachShader",
    "deleteShader",
    "getShaderParameter",
    "getShaderInfoLog",
    "getShaderSource",
    "isShader",
    "VERTEX_SHADER",
    "FRAGMENT_SHADER",
    "WebGLShader",
];

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read web/") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            walk(&p, out);
        } else if matches!(
            p.extension().and_then(|x| x.to_str()),
            Some("js" | "mjs" | "css" | "html")
        ) {
            out.push(p);
        }
    }
}

/// The words of `text`: split on anything that is not a letter or digit, and inside camelCase
/// (`lensFlare` is `lens` and `flare`), so a compound cannot hide a banned word. An identifier that
/// is exactly a `WEBGL_MEMBERS` entry is skipped whole.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    let mut out = Vec::new();
    for ident in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|w| !w.is_empty())
    {
        if WEBGL_MEMBERS.contains(&ident) {
            continue;
        }
        for run in ident
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            let mut word = String::new();
            let mut prev_lower = false;
            for c in run.chars() {
                if c.is_ascii_uppercase() && prev_lower {
                    out.push(std::mem::take(&mut word).to_ascii_lowercase());
                }
                prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
                word.push(c);
            }
            out.push(word.to_ascii_lowercase());
        }
    }
    out.into_iter()
}

#[test]
fn web_holds_no_workbench_vocabulary() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let mut files = Vec::new();
    walk(&web, &mut files);
    assert!(files.len() >= 7, "found the page's files: {files:?}");
    let mut hits = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).expect("read");
        for w in words(&text) {
            if BANNED.contains(&w.as_str()) {
                hits.push(format!("{}: {w}", f.display()));
            }
        }
    }
    assert!(hits.is_empty(), "workbench vocabulary in web/:\n{}", hits.join("\n"));
}

#[test]
fn the_check_catches_a_word_inside_a_compound() {
    let planted = "const lensFlare = spotDiagram; let dmg_sprite = 1;";
    let found: Vec<String> = words(planted).filter(|w| BANNED.contains(&w.as_str())).collect();
    assert_eq!(found, vec!["lens", "spot", "dmg", "sprite"]);
}

#[test]
fn the_check_itself_catches_a_planted_word() {
    let planted = "const lens = 1; // a Spot diagram";
    let found: Vec<String> = words(planted).filter(|w| BANNED.contains(&w.as_str())).collect();
    assert_eq!(found, vec!["lens", "spot"]);
}

fn banned_in(text: &str) -> Vec<String> {
    words(text).filter(|w| BANNED.contains(&w.as_str())).collect()
}

#[test]
fn the_webgl_members_are_allowed_as_exact_identifiers() {
    let planted = "const s = gl.createShader(gl.VERTEX_SHADER); gl.shaderSource(s, t); gl.compileShader(s);\n\
                   if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) log = gl.getShaderInfoLog(s);\n\
                   gl.attachShader(p, s); gl.deleteShader(s); /** @type {WebGLShader} */ let f = gl.FRAGMENT_SHADER;";
    assert_eq!(banned_in(planted), Vec::<String>::new());
}

#[test]
fn a_bare_shader_word_or_another_use_of_it_is_still_refused() {
    assert_eq!(banned_in("const shader = 1;"), vec!["shader"]);
    assert_eq!(banned_in("// a Shader cache"), vec!["shader"]);
    assert_eq!(
        banned_in("makeShaderText(shaderCache, SHADER_COUNT)"),
        vec!["shader", "shader", "shader"]
    );
    // an allowed name is exact: a longer identifier built on it, or a case change, is not allowed
    assert_eq!(banned_in("gl.createShaderPool()"), vec!["shader"]);
    assert_eq!(banned_in("my_VERTEX_SHADER"), vec!["shader"]);
}
