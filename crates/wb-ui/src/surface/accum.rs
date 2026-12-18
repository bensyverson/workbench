//! An accumulating surface's requests (`[gpu.accumulate]`): its show program, its pass program, and one draw of the
//! pass program that carries the show's id, the passes and the show's words after its own (`GpuTable::accumulates`).

use super::{Compiled, Drawn, Refusal, Surfaces, Update, captures_of, draw_words, table_for};
use crate::dom::{Accumulating, Canvas};
use crate::findings::MAX_PASSES;
use crate::view::CanvasAt;
use bench_check::Checked;
use bench_gpu::Role;
use std::rc::Rc;
use wb_abi::schema::gpu_texture_format;
use wb_abi::{GPU_ACCUMULATOR, GpuTable, GpuTexture, Request};

/// The row both programs list for the sum so far: the page's own texture, so its size here is nominal.
pub(super) fn accumulator_row() -> GpuTexture {
    GpuTexture {
        name: GPU_ACCUMULATOR.to_owned(),
        format: gpu_texture_format::RGBA32F,
        width: 1,
        height: 1,
    }
}

/// A program of an accumulating surface: its GLSL and the table it is sent with.
struct Part {
    glsl: String,
    table: GpuTable,
}

impl Surfaces {
    /// The requests for one accumulating canvas `node` of `scope`: its programs (each once, the show first) and, when
    /// anything it reads changed, one draw. The page restarts the sum from pass 0 at every draw.
    pub(super) fn update_accumulating(
        &mut self,
        scope: u32,
        ck: &Checked,
        at: &CanvasAt<'_>,
        acc: &Accumulating,
        size: (u32, u32),
        out: &mut Update,
    ) {
        let (node, canvas) = (at.id, at.canvas);
        let mut refuse = |this: &mut Surfaces, message: String| {
            out.refused.push(Refusal { node, message });
            this.drawn.remove(&(scope, node));
        };
        if !(1..=MAX_PASSES).contains(&acc.passes) {
            let message = format!(
                "an accumulating surface sums from 1 to {MAX_PASSES} passes, and its `passes` is {} (W020)",
                acc.passes
            );
            return refuse(self, message);
        }
        match self.accumulating_parts(ck, canvas, acc, size) {
            Ok((show, pass, show_words, pass_words)) => {
                let mut id_of = |this: &mut Surfaces, part: &Part| {
                    let key = (part.glsl.clone(), part.table.encode());
                    match this.programs.get(&key) {
                        Some(id) => *id,
                        None => {
                            let id = this.programs.len() as u32 + 1;
                            out.requests.push(Request::GpuProgram {
                                id,
                                glsl: key.0.clone(),
                                table: key.1.clone(),
                            });
                            this.programs.insert(key, id);
                            id
                        }
                    }
                };
                let show_id = id_of(self, &show);
                let pass_id = id_of(self, &pass);
                let mut words = pass_words;
                words.push(show_id);
                words.push(acc.passes as u32);
                words.extend(show_words);
                let now = Drawn {
                    program: pass_id,
                    size,
                    words,
                };
                if self.drawn.get(&(scope, node)) != Some(&now) {
                    out.requests.push(Request::GpuDraw {
                        program: pass_id,
                        node,
                        width: size.0,
                        height: size.1,
                        words: now.words.clone(),
                    });
                    self.drawn.insert((scope, node), now);
                }
            }
            Err(message) => refuse(self, message),
        }
    }

    /// The show part and the pass part, and the words each is drawn with.
    fn accumulating_parts(
        &mut self,
        ck: &Checked,
        canvas: &Canvas,
        acc: &Accumulating,
        size: (u32, u32),
    ) -> Result<(Part, Part, Vec<u32>, Vec<u32>), String> {
        let pass: Rc<Compiled> = self.compile(ck, &canvas.shader, Role::Pass)?;
        let held = captures_of(&canvas.shader);
        let mut table = table_for(&pass, held)?;
        table.textures.push(accumulator_row());
        let pass_words = draw_words(&pass, held, Some(canvas.frame), size)?;
        let pass_part = Part {
            glsl: pass.glsl.source.clone(),
            table,
        };
        let (show_part, show_words) = match &acc.show {
            Some(f) => {
                let show = self.compile(ck, f, Role::Show)?;
                let held = captures_of(f);
                let mut table = table_for(&show, held)?;
                table.textures.push(accumulator_row());
                let words = draw_words(&show, held, None, size)?;
                (
                    Part {
                        glsl: show.glsl.source.clone(),
                        table,
                    },
                    words,
                )
            }
            None => (
                Part {
                    glsl: bench_gpu::emit_mean().source,
                    table: GpuTable {
                        uniforms: Vec::new(),
                        textures: vec![accumulator_row()],
                    },
                },
                Vec::new(),
            ),
        };
        Ok((show_part, pass_part, show_words, pass_words))
    }
}
