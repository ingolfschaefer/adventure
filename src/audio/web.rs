//! Sound in the browser: a WebAudio `ScriptProcessorNode` pulls blocks from the same mixer that
//! feeds rodio natively. Browsers start audio only after a user gesture, so the context resumes on
//! the first click or key press.

use super::{MixState, SAMPLE_RATE};
use std::sync::{Arc, Mutex};
use wasm_bindgen::prelude::*;

/// Frames per block the browser asks for: about 93 ms at 44.1 kHz. Smaller blocks react faster but
/// crackle as soon as the page is busy for a moment (the mixer runs on the page's main thread).
const BLOCK: u32 = 4096;

#[wasm_bindgen(inline_js = r#"
export function startAudio(rate, frames, pull) {
  const Ctx = globalThis.AudioContext || globalThis.webkitAudioContext;
  if (!Ctx) throw new Error("this browser has no WebAudio");
  const ctx = new Ctx({ sampleRate: rate });
  const node = ctx.createScriptProcessor(frames, 0, 2);
  node.onaudioprocess = (e) => {
    const l = e.outputBuffer.getChannelData(0);
    const r = e.outputBuffer.getChannelData(1);
    const s = pull(l.length); // interleaved stereo
    for (let i = 0; i < l.length; i++) {
      l[i] = s[2 * i];
      r[i] = s[2 * i + 1];
    }
  };
  node.connect(ctx.destination);
  const resume = () => { if (ctx.state === "suspended") ctx.resume(); };
  for (const ev of ["pointerdown", "keydown", "touchend"]) addEventListener(ev, resume, { capture: true });
  resume();
  globalThis.__gauklerAudio = { ctx, node }; // for the browser console
  return ctx;
}

export function stopAudio(ctx) {
  ctx.close();
}
"#)]
extern "C" {
    #[wasm_bindgen(catch, js_name = startAudio)]
    fn start_audio(
        rate: u32,
        frames: u32,
        pull: &Closure<dyn FnMut(u32) -> Vec<f32>>,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = stopAudio)]
    fn stop_audio(ctx: &JsValue);
}

/// The running WebAudio output; dropping it closes the audio context.
pub struct Output {
    ctx: JsValue,
    _pull: Closure<dyn FnMut(u32) -> Vec<f32>>,
}

impl Output {
    pub fn open(state: Arc<Mutex<MixState>>) -> Result<Output, String> {
        let pull = Closure::<dyn FnMut(u32) -> Vec<f32>>::new(move |frames: u32| {
            let mut buf = vec![0.0; frames as usize * 2];
            if let Ok(mut st) = state.lock() {
                st.mix(&mut buf);
            }
            buf
        });
        let ctx = start_audio(SAMPLE_RATE, BLOCK, &pull).map_err(|e| format!("{e:?}"))?;
        Ok(Output { ctx, _pull: pull })
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        stop_audio(&self.ctx);
    }
}
