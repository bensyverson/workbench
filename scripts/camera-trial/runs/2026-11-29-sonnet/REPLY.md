*The leg's closing reply, from its transcript, saved by the integrator.*

**Difficulty: 2 out of 5.** `./check.sh` exits 0 after two runs. All five film checks match the checker's trace, including after the radius edit. I haven't seen the page, so the drawing, the radius drag and the f-number control are unverified.

The hardest part was choosing the camera's clock. The camera only reacts to the lens arriving on a wire, and the lens part runs only on demand. According to the run docs, two demand parts together produce no instants until a person does something, so a demand camera would start with a blank film and stay that way until then. The first state can't help, because `init` isn't given the inputs. I used a frame clock that compares the incoming lens on every frame and re-traces only when it has changed. I reasoned this from the docs and didn't try the demand version. The likely cost, also untested, is that dragging a radius on a paused page won't update the photograph until the run resumes. It's listed under Gaps in `REPORT.md`, with the smallest change that would fix it.

The hand-in is in `/private/tmp/AQdd7m-camera-sonnet`: the `filmcam/` package, `workbench.js`, the five glues under `checks/` and `REPORT.md`. `lensbench/` is unchanged.
