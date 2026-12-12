//! Asset pipeline tool.

use anyhow::{Result, bail};
use gaukler::gfx::{Bitmap, BlitOpts, Rect, rgb};
use gaukler::imgproc::{self, Dither, Indexed};
use gaukler::text::{Align, Font, Style};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const USAGE: &str = "\
usage: assettool <command> ...
  font <file.font> <out.png>     render a preview sheet of a pixel font
  sfx <file.sfx> [--wav out.wav] [--quiet]
                                 play a synthesized effect (and/or export it as WAV)
  song <file.song> [--wav out.wav] [--quiet] [--seconds N]
                                 play a song once (or N seconds, looping), print its structure

image commands (all write indexed PNGs with at most 256 colours;
common options: --colors N (default 256), --dither none|ordered|fs,
--scale area|kopf: how sprite, sheet and icon shrink (area average, or content-adaptive after
Kopf et al. 2013: keeps thin lines and small details, about a second per figure),
--outline: darken the silhouette's edge pixels (selective outline),
--grid CxR --cell I: use only cell I (row-major, from 0) of a CxR grid of the input):
  bg <in> <out> [--size 320x160] [--sharpen 0.5] [--anchor-x 0.5] [--anchor-y 0.5] [--trim] [--inset 0.05]
                                 crop to the aspect ratio, area-downscale to the exact size
                                 (--trim: first crop away a magenta surrounding, --inset: then a
                                 border of that fraction, e.g. a drawn frame; also for portraits)
  sprite <in> <out> --height H [--tol 90] [--no-key] [--flip]
                                 chroma-key magenta, crop to content, scale to height, binary alpha
  sheet <in> <outdir> --frames N --height H [--name walk_right] [--fps F] [--events 1:step,4:step] [--flip]
        [--take a..b] [--align bottom|top]
                                 (--take keeps only frames a..b of the N found; --align top for hanging things)
                                 split a strip into frames (foot point bottom centre), write
                                 <outdir>/<name>.png and the costume.json fragment <outdir>/<name>.json
  icon <in> <out> [--size 30] [--no-key]
                                 keyed, cropped icon centred in a square (or WxH) with alpha
  cutout <in> <out> --rect x,y,w,h [--poly x,y,x,y,...] [--diff <base> [--diff-tol 60]]
                                 cut a region out of a (processed) background, e.g. an object state
                                 or a walk-behind layer; pixels outside the polygon become transparent;
                                 with --diff only pixels that differ from <base> are kept (decorations
                                 cut from a state variant of the background)
  swing <in> <base> <out> --rect x,y,w,h --poly x,y,... --pivot x,y [--angles -12,0,12,0]
                                 animation sheet of an element of a processed background swinging
                                 around a pivot (a bell), drawn over the same region of <base>
                                 (the background without the element)
  palette <in> <out>             reduce an existing image to at most 256 colours
  contact <dir> <out.png>        contact sheet of all PNGs below dir, with sizes and colour counts
  zoom <in> <out> [N]            nearest-neighbour enlargement (default 3x) for viewing
  check <dir>                    check sizes, colour limit, indexed format and binary alpha
                                 of a game's assets/ directory (exit code 1 on violations)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("font") if args.len() == 3 => font_preview(Path::new(&args[1]), Path::new(&args[2])),
        Some(cmd @ ("sfx" | "song")) if args.len() >= 2 => audio_cmd(cmd, &args[1..]),
        Some("bg") if args.len() >= 3 => cmd_bg(&args[1], &args[2], &Opts::parse(&args[3..])?),
        Some("sprite") if args.len() >= 3 => cmd_sprite(&args[1], &args[2], &Opts::parse(&args[3..])?),
        Some("sheet") if args.len() >= 3 => cmd_sheet(&args[1], &args[2], &Opts::parse(&args[3..])?),
        Some("icon") if args.len() >= 3 => cmd_icon(&args[1], &args[2], &Opts::parse(&args[3..])?),
        Some("cutout") if args.len() >= 3 => cmd_cutout(&args[1], &args[2], &Opts::parse(&args[3..])?),
        Some("swing") if args.len() >= 4 => {
            cmd_swing(&args[1], &args[2], &args[3], &Opts::parse(&args[4..])?)
        }
        Some("palette") if args.len() >= 3 => cmd_palette(&args[1], &args[2], &Opts::parse(&args[3..])?),
        Some("contact") if args.len() == 3 => cmd_contact(Path::new(&args[1]), Path::new(&args[2])),
        Some("zoom") if args.len() >= 3 => {
            let k: i32 = args.get(3).map(|s| s.parse()).transpose()?.unwrap_or(3);
            let img = Bitmap::load_png(Path::new(&args[1]))?;
            let mut big = Bitmap::new(img.w * k, img.h * k);
            big.draw(&img, 0, 0, BlitOpts { size: Some((img.w * k, img.h * k)), ..Default::default() });
            big.save_png(Path::new(&args[2]))
        }
        Some("check") if args.len() == 2 => cmd_check(Path::new(&args[1])),
        _ => bail!("{USAGE}"),
    }
}

/// Renders every glyph (with a baseline guide) and sample text at 1× and 3×.
fn font_preview(src: &Path, out: &Path) -> Result<()> {
    let font = Font::parse(&std::fs::read_to_string(src)?)?;
    let mut chars: Vec<char> = font.glyphs.keys().copied().collect();
    chars.sort();
    let samples = [
        "The quick brown fox jumps over the lazy dog. 0123456789",
        "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG!?",
        "Ser Florian Strahlemann, Bruni Kupferzopf & Elowen Tauglanz",
        "Schummerbrück: Größe, Übermut, Ärger, Öl – “quotes” ‘single’ … 50% (ok) [x] {y}",
        "Use mace with shift bell. Give gulden to Gnatz. Look at Wabbel.",
        "café naïve señor façade – @#$%^&*_+=<>/\\|~`;:",
    ];
    let cols = 24;
    let cell = (14, font.cell_h + 6);
    let rows = chars.len().div_ceil(cols) as i32;
    let w = 340;
    let h = 8 + rows * cell.1 + 8 + samples.len() as i32 * font.line_h + 8;
    let mut img = Bitmap::filled(w, h, rgb(24, 20, 32));
    for (i, ch) in chars.iter().enumerate() {
        let x = 4 + (i % cols) as i32 * cell.0;
        let y = 4 + (i / cols) as i32 * cell.1;
        img.hline(x - 1, x + 12, y + font.baseline, rgb(70, 50, 60));
        font.draw(&mut img, x, y, &ch.to_string(), rgb(255, 255, 255));
    }
    let mut y = 8 + rows * cell.1;
    for s in samples {
        font.draw_lines(
            &mut img,
            4,
            y,
            w - 8,
            &[s.to_string()],
            rgb(240, 230, 200),
            Align::Left,
            Style::Plain,
        );
        y += font.line_h;
    }
    let mut big = Bitmap::new(w * 3, h * 3);
    big.draw(&img, 0, 0, BlitOpts { size: Some((w * 3, h * 3)), ..Default::default() });
    big.save_png(out)?;
    println!("{} glyphs, preview written to {}", chars.len(), out.display());
    Ok(())
}

/// `assettool sfx|song <file> [--wav out.wav] [--quiet] [--seconds N]`
fn audio_cmd(cmd: &str, args: &[String]) -> Result<()> {
    use gaukler::audio::synth;
    let path = Path::new(&args[0]);
    let mut wav = None;
    let mut quiet = false;
    let mut seconds = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--wav" => {
                wav = args.get(i + 1).cloned();
                i += 1;
            }
            "--quiet" => quiet = true,
            "--seconds" => {
                seconds = args.get(i + 1).and_then(|s| s.parse::<f32>().ok());
                i += 1;
            }
            a => bail!("unknown option {a}"),
        }
        i += 1;
    }
    let t = std::time::Instant::now();
    let (pcm, warnings) = synth::render_file(path, synth::SAMPLE_RATE)?;
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    if cmd == "song" {
        let (song, _) = synth::parse_song(&std::fs::read_to_string(path)?)?;
        println!("{}", synth::describe_song(&song));
    }
    println!(
        "{}: {:.2} s, peak {:.2}, rendered in {} ms",
        path.display(),
        pcm.duration(),
        pcm.peak(),
        t.elapsed().as_millis()
    );
    if let Some(w) = wav {
        synth::write_wav(&pcm, Path::new(&w))?;
        println!("wrote {w}");
    }
    if !quiet {
        gaukler::audio::play_blocking(pcm, seconds)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Image commands (§20)

/// `--key value` options and `--flag` switches.
struct Opts(HashMap<String, Option<String>>);

const FLAGS: &[&str] = &["no-key", "flip", "trim", "outline"];

impl Opts {
    fn parse(args: &[String]) -> Result<Opts> {
        let mut m = HashMap::new();
        let mut i = 0;
        while i < args.len() {
            let Some(k) = args[i].strip_prefix("--") else { bail!("unexpected argument {}", args[i]) };
            if FLAGS.contains(&k) {
                m.insert(k.to_string(), None);
            } else {
                let v = args.get(i + 1).ok_or_else(|| anyhow::anyhow!("--{k} needs a value"))?;
                m.insert(k.to_string(), Some(v.clone()));
                i += 1;
            }
            i += 1;
        }
        Ok(Opts(m))
    }
    fn flag(&self, k: &str) -> bool {
        self.0.contains_key(k)
    }
    fn str(&self, k: &str) -> Option<&str> {
        self.0.get(k).and_then(|v| v.as_deref())
    }
    fn num<T: std::str::FromStr>(&self, k: &str, default: T) -> Result<T> {
        match self.str(k) {
            None => Ok(default),
            Some(v) => v.parse().map_err(|_| anyhow::anyhow!("--{k}: bad number {v}")),
        }
    }
    fn size(&self, k: &str, default: (i32, i32)) -> Result<(i32, i32)> {
        match self.str(k) {
            None => Ok(default),
            Some(v) => parse_size(v).ok_or_else(|| anyhow::anyhow!("--{k}: expected WxH or N, got {v}")),
        }
    }
    fn quantize(&self, img: &Bitmap) -> Result<Indexed> {
        let colors = self.num("colors", 256usize)?;
        let dither = Dither::parse(self.str("dither").unwrap_or("none"))?;
        let mut q = imgproc::quantize(img, colors, dither);
        if self.flag("outline") {
            imgproc::outline(&mut q);
        }
        Ok(q)
    }
}

fn parse_size(v: &str) -> Option<(i32, i32)> {
    match v.split_once('x') {
        Some((w, h)) => Some((w.parse().ok()?, h.parse().ok()?)),
        None => v.parse().ok().map(|n| (n, n)),
    }
}

fn write_indexed(q: &Indexed, out: &Path) -> Result<()> {
    imgproc::save_indexed(q, out)?;
    println!("{}: {}x{}, {} colours", out.display(), q.w, q.h, q.palette.len());
    Ok(())
}

fn flip_x(img: &Bitmap) -> Bitmap {
    let mut out = img.clone();
    for y in 0..img.h {
        for x in 0..img.w {
            out.px[(y * img.w + x) as usize] = img.get(img.w - 1 - x, y);
        }
    }
    out
}

fn cmd_bg(input: &str, out: &str, o: &Opts) -> Result<()> {
    let (w, h) = o.size("size", (320, 160))?;
    let mut img = load(Path::new(input), o)?;
    if o.flag("trim") {
        // crop to what is left after keying out the magenta surroundings
        let k = imgproc::chroma_key(&img, imgproc::border_key(&img), o.num("tol", 90.0)?);
        if let Some(b) = k.opaque_bounds() {
            img = img.crop(b);
        }
    }
    let inset: f32 = o.num("inset", 0.0)?;
    if inset > 0.0 {
        let (dx, dy) = ((img.w as f32 * inset) as i32, (img.h as f32 * inset) as i32);
        img = img.crop(Rect::new(dx, dy, img.w - 2 * dx, img.h - 2 * dy));
    }
    let img = img.opaque();
    let img = imgproc::crop_to_aspect(&img, w, h, o.num("anchor-x", 0.5)?, o.num("anchor-y", 0.5)?);
    let mut img = imgproc::resize_area(&img, w, h);
    let amount: f32 = o.num("sharpen", 0.0)?;
    if amount > 0.0 {
        img = imgproc::sharpen(&img, amount);
    }
    write_indexed(&o.quantize(&img.opaque())?, Path::new(out))
}

/// Keys out the background (unless `--no-key`) and binarizes alpha.
fn keyed(path: &Path, o: &Opts) -> Result<Bitmap> {
    let mut img = load(path, o)?;
    if o.flag("flip") {
        img = flip_x(&img);
    }
    if !o.flag("no-key") {
        let key = imgproc::border_key(&img);
        img = imgproc::chroma_key(&img, key, o.num("tol", 90.0)?);
    }
    imgproc::binarize_alpha(&mut img, 128);
    imgproc::despeckle(&mut img, 2);
    Ok(img)
}

/// Scales a keyed image by `f` with binary alpha (`--scale area`: alpha threshold after area
/// averaging; `--scale kopf`: content-adaptive).
fn scale_sprite(img: &Bitmap, f: f64, o: &Opts) -> Result<Bitmap> {
    let w = ((img.w as f64 * f).round() as i32).max(1);
    let h = ((img.h as f64 * f).round() as i32).max(1);
    match o.str("scale").unwrap_or("area") {
        "area" => {
            let mut s = imgproc::resize_area(img, w, h);
            imgproc::binarize_alpha(&mut s, 110);
            Ok(s)
        }
        "kopf" => Ok(imgproc::kopf::downscale(img, w, h)),
        m => bail!("--scale: expected area or kopf, got {m}"),
    }
}

fn cmd_sprite(input: &str, out: &str, o: &Opts) -> Result<()> {
    let img = keyed(Path::new(input), o)?;
    let b = img.opaque_bounds().ok_or_else(|| anyhow::anyhow!("{input}: nothing left after chroma key"))?;
    let img = img.crop(b);
    let height: i32 = o.num("height", img.h)?;
    let s = scale_sprite(&img, height as f64 / img.h as f64, o)?;
    let s = match s.opaque_bounds() {
        Some(r) => s.crop(r),
        None => s,
    };
    write_indexed(&o.quantize(&s)?, Path::new(out))
}

/// Finds frame boxes in a strip: runs of non-empty columns; falls back to equal cells.
fn find_frames(img: &Bitmap, frames: usize) -> Vec<Rect> {
    let col_has = |x: i32| (0..img.h).any(|y| img.get(x, y) >> 24 != 0);
    let mut runs: Vec<(i32, i32)> = Vec::new();
    let mut start = None;
    for x in 0..=img.w {
        let on = x < img.w && col_has(x);
        match (on, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                runs.push((s, x));
                start = None;
            }
            _ => {}
        }
    }
    // merge tiny gaps / tiny runs (detached hands, feathers) into neighbours until we have `frames`
    runs.retain(|r| r.1 - r.0 >= 2);
    while runs.len() > frames {
        // merge the pair with the smallest gap
        let i = (0..runs.len() - 1).min_by_key(|i| runs[i + 1].0 - runs[*i].1).unwrap();
        runs[i].1 = runs[i + 1].1;
        runs.remove(i + 1);
    }
    let cols: Vec<(i32, i32)> = if runs.len() == frames {
        runs
    } else {
        eprintln!("warning: found {} separate figures, using {frames} equal cells", runs.len());
        (0..frames as i32).map(|i| (i * img.w / frames as i32, (i + 1) * img.w / frames as i32)).collect()
    };
    cols.iter()
        .map(|&(x0, x1)| {
            let cell = img.crop(Rect::new(x0, 0, x1 - x0, img.h));
            match cell.opaque_bounds() {
                Some(r) => Rect::new(x0 + r.x, r.y, r.w, r.h),
                None => Rect::new(x0, 0, x1 - x0, img.h),
            }
        })
        .collect()
}

fn cmd_sheet(input: &str, outdir: &str, o: &Opts) -> Result<()> {
    let frames: usize = o.num("frames", 0)?;
    if frames == 0 {
        bail!("sheet needs --frames N");
    }
    let img = keyed(Path::new(input), o)?;
    let mut boxes = find_frames(&img, frames);
    if let Some(take) = o.str("take") {
        let (a, b) = take.split_once("..").ok_or_else(|| anyhow::anyhow!("--take: expected a..b"))?;
        let (a, b): (usize, usize) = (a.parse()?, b.parse()?);
        if a > b || b >= boxes.len() {
            bail!("--take {a}..{b} outside 0..{}", boxes.len() - 1);
        }
        boxes = boxes[a..=b].to_vec();
    }
    let frames = boxes.len();
    let tallest = boxes.iter().map(|r| r.h).max().unwrap_or(1);
    let height: i32 = o.num("height", tallest)?;
    let f = height as f64 / tallest as f64;
    let align = o.str("align").unwrap_or("bottom");
    // common reference lines: lowest content row (feet) or highest (a hanging bell)
    let bottom = boxes.iter().map(|r| r.y + r.h).max().unwrap();
    let top = boxes.iter().map(|r| r.y).min().unwrap();
    // frames in parallel (content-adaptive scaling takes about a second per frame)
    let img = &img;
    let scaled: Vec<(Bitmap, i32)> = std::thread::scope(|sc| {
        let jobs: Vec<_> = boxes
            .iter()
            .map(|&r| {
                sc.spawn(move || -> Result<(Bitmap, i32)> {
                    let s = scale_sprite(&img.crop(r), f, o)?;
                    let off = match align {
                        "top" => ((r.y - top) as f64 * f).round() as i32,
                        _ => ((bottom - (r.y + r.h)) as f64 * f).round() as i32,
                    };
                    Ok((s, off))
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().expect("frame thread panicked")).collect::<Result<Vec<_>>>()
    })?;
    let fw = scaled.iter().map(|(s, _)| s.w).max().unwrap() + 2;
    let fh = scaled.iter().map(|(s, l)| s.h + l).max().unwrap();
    let mut sheet = Bitmap::new(fw * frames as i32, fh);
    for (i, (s, off)) in scaled.iter().enumerate() {
        let x = i as i32 * fw + (fw - s.w) / 2;
        let y = if align == "top" { *off } else { fh - off - s.h };
        sheet.blit(s, x, y);
    }
    let name = o.str("name").map(str::to_string).unwrap_or_else(|| {
        Path::new(input).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("anim".into())
    });
    let dir = PathBuf::from(outdir);
    write_indexed(&o.quantize(&sheet)?, &dir.join(format!("{name}.png")))?;
    let mut anim = serde_json::json!({
        "sheet": format!("{name}.png"),
        "frameSize": [fw, fh],
        "frames": (0..frames).collect::<Vec<_>>(),
    });
    if let Some(fps) = o.str("fps") {
        anim["fps"] = serde_json::json!(fps.parse::<f32>()?);
    }
    if let Some(ev) = o.str("events") {
        let mut m = serde_json::Map::new();
        for e in ev.split(',') {
            let (k, v) = e.split_once(':').ok_or_else(|| anyhow::anyhow!("--events: expected i:name"))?;
            m.insert(k.trim().to_string(), serde_json::json!(v.trim()));
        }
        anim["events"] = serde_json::Value::Object(m);
    }
    let fragment = serde_json::json!({ "anchor": [fw / 2, fh - 1], "animations": { name.clone(): anim } });
    let text = serde_json::to_string_pretty(&fragment)?;
    std::fs::write(dir.join(format!("{name}.json")), &text)?;
    println!("{text}");
    Ok(())
}

fn cmd_icon(input: &str, out: &str, o: &Opts) -> Result<()> {
    let (w, h) = o.size("size", (30, 30))?;
    let img = keyed(Path::new(input), o)?;
    let b = img.opaque_bounds().ok_or_else(|| anyhow::anyhow!("{input}: nothing left after chroma key"))?;
    let img = img.crop(b);
    let f = ((w - 2) as f64 / img.w as f64).min((h - 2) as f64 / img.h as f64);
    let s = scale_sprite(&img, f, o)?;
    let mut canvas = Bitmap::new(w, h);
    canvas.blit(&s, (w - s.w) / 2, (h - s.h) / 2);
    write_indexed(&o.quantize(&canvas)?, Path::new(out))
}

/// Loads an image, honouring `--grid CxR --cell I`.
fn load(path: &Path, o: &Opts) -> Result<Bitmap> {
    let img = Bitmap::load_png(path)?;
    let Some((cols, rows)) = o
        .str("grid")
        .map(|g| parse_size(g).ok_or_else(|| anyhow::anyhow!("--grid: expected CxR")))
        .transpose()?
    else {
        return Ok(img);
    };
    let i: i32 = o.num("cell", 0)?;
    if i >= cols * rows {
        bail!("--cell {i} outside a {cols}x{rows} grid");
    }
    let (c, r) = (i % cols, i / cols);
    let (x0, x1) = (c * img.w / cols, (c + 1) * img.w / cols);
    let (y0, y1) = (r * img.h / rows, (r + 1) * img.h / rows);
    Ok(img.crop(Rect::new(x0, y0, x1 - x0, y1 - y0)))
}

fn parse_ints(s: &str) -> Result<Vec<i32>> {
    s.split(',').map(|v| v.trim().parse::<i32>().map_err(|_| anyhow::anyhow!("bad number {v}"))).collect()
}

fn cmd_cutout(input: &str, out: &str, o: &Opts) -> Result<()> {
    let img = load(Path::new(input), o)?;
    let r = parse_ints(o.str("rect").ok_or_else(|| anyhow::anyhow!("cutout needs --rect x,y,w,h"))?)?;
    if r.len() != 4 {
        bail!("--rect needs x,y,w,h");
    }
    let mut cut = img.crop(Rect::new(r[0], r[1], r[2], r[3]));
    if let Some(poly) = o.str("poly") {
        let v = parse_ints(poly)?;
        let pts: Vec<gaukler::gfx::Point> =
            v.chunks(2).map(|p| gaukler::gfx::Point(p[0] - r[0], p[1] - r[1])).collect();
        for y in 0..cut.h {
            for x in 0..cut.w {
                if !gaukler::gfx::point_in_polygon(&pts, x as f32 + 0.5, y as f32 + 0.5) {
                    cut.px[(y * cut.w + x) as usize] = 0;
                }
            }
        }
    }
    if let Some(base) = o.str("diff") {
        let base = load(Path::new(base), o)?.crop(Rect::new(r[0], r[1], r[2], r[3]));
        let tol: f32 = o.num("diff-tol", 60.0)?;
        let differs = |a: u32, b: u32| {
            let d = |s: u32| (((a >> s) & 255) as f32 - ((b >> s) & 255) as f32).powi(2);
            (d(16) + d(8) + d(0)).sqrt() > tol
        };
        let mut keep: Vec<bool> =
            cut.px.iter().zip(&base.px).map(|(a, b)| a >> 24 != 0 && differs(*a, *b)).collect();
        // close small gaps: keep pixels with at least 4 kept neighbours, drop isolated ones
        for _ in 0..2 {
            let prev = keep.clone();
            for y in 0..cut.h {
                for x in 0..cut.w {
                    let mut n = 0;
                    for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= 0 && ny >= 0 && nx < cut.w && ny < cut.h && prev[(ny * cut.w + nx) as usize]
                        {
                            n += 1;
                        }
                    }
                    let i = (y * cut.w + x) as usize;
                    keep[i] = if prev[i] { n >= 2 } else { n >= 5 };
                }
            }
        }
        for (p, k) in cut.px.iter_mut().zip(keep) {
            if !k {
                *p = 0;
            }
        }
    }
    println!("pos [{}, {}]", r[0], r[1]);
    write_indexed(&o.quantize(&cut)?, Path::new(out))
}

fn cmd_swing(input: &str, base: &str, out: &str, o: &Opts) -> Result<()> {
    let img = load(Path::new(input), o)?;
    let base = load(Path::new(base), o)?;
    let r = parse_ints(o.str("rect").ok_or_else(|| anyhow::anyhow!("swing needs --rect x,y,w,h"))?)?;
    let poly = parse_ints(o.str("poly").ok_or_else(|| anyhow::anyhow!("swing needs --poly"))?)?;
    let pivot = parse_ints(o.str("pivot").ok_or_else(|| anyhow::anyhow!("swing needs --pivot x,y"))?)?;
    let angles: Vec<f64> = o
        .str("angles")
        .unwrap_or("-12,0,12,0")
        .split(',')
        .map(|a| a.trim().parse::<f64>().map_err(|_| anyhow::anyhow!("bad angle {a}")))
        .collect::<Result<_>>()?;
    if r.len() != 4 || pivot.len() != 2 || poly.len() < 6 {
        bail!("swing: bad --rect, --pivot or --poly");
    }
    let pts: Vec<gaukler::gfx::Point> = poly.chunks(2).map(|p| gaukler::gfx::Point(p[0], p[1])).collect();
    let (w, h) = (r[2], r[3]);
    let mut sheet = Bitmap::new(w * angles.len() as i32, h);
    for (i, a) in angles.iter().enumerate() {
        let (sin, cos) = a.to_radians().sin_cos();
        for y in 0..h {
            for x in 0..w {
                let (rx, ry) = (r[0] + x, r[1] + y);
                // inverse rotation around the pivot: which source pixel lands here?
                let (dx, dy) = (rx as f64 + 0.5 - pivot[0] as f64, ry as f64 + 0.5 - pivot[1] as f64);
                let sx = (pivot[0] as f64 + dx * cos + dy * sin).floor() as i32;
                let sy = (pivot[1] as f64 - dx * sin + dy * cos).floor() as i32;
                let inside = gaukler::gfx::point_in_polygon(&pts, sx as f32 + 0.5, sy as f32 + 0.5);
                let c = if inside { img.get(sx, sy) } else { base.get(rx, ry) };
                sheet.set(i as i32 * w + x, y, c | 0xff00_0000);
            }
        }
    }
    println!("pos [{}, {}], frameSize [{w}, {h}], {} frames", r[0], r[1], angles.len());
    write_indexed(&o.quantize(&sheet)?, Path::new(out))
}

fn cmd_palette(input: &str, out: &str, o: &Opts) -> Result<()> {
    let mut img = load(Path::new(input), o)?;
    imgproc::binarize_alpha(&mut img, 128);
    write_indexed(&o.quantize(&img)?, Path::new(out))
}

fn pngs_below(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "png") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn cmd_contact(dir: &Path, out: &Path) -> Result<()> {
    let font = Font::builtin();
    let files = pngs_below(dir);
    if files.is_empty() {
        bail!("no PNGs below {}", dir.display());
    }
    let (cell_w, thumb_h, label_h) = (164, 84, 2 * font.line_h + 2);
    let cols = 6;
    let rows = files.len().div_ceil(cols) as i32;
    let mut sheet =
        Bitmap::filled(cols as i32 * cell_w + 4, rows * (thumb_h + label_h + 6) + 4, rgb(36, 30, 44));
    for (i, p) in files.iter().enumerate() {
        let (img, info) = imgproc::inspect(p)?;
        let x = 4 + (i % cols) as i32 * cell_w;
        let y = 4 + (i / cols) as i32 * (thumb_h + label_h + 6);
        // checkerboard behind transparent images
        for cy in 0..thumb_h / 4 {
            for cx in 0..(cell_w - 4) / 4 {
                let c = if (cx + cy) % 2 == 0 { rgb(60, 54, 70) } else { rgb(72, 66, 84) };
                sheet.fill_rect(Rect::new(x + cx * 4, y + cy * 4, 4, 4), c);
            }
        }
        let max_w = cell_w - 4;
        let scale = (max_w as f64 / img.w as f64).min(thumb_h as f64 / img.h as f64);
        let (tw, th) = if scale >= 1.0 {
            let k = scale.floor().min(4.0) as i32;
            (img.w * k, img.h * k)
        } else {
            ((img.w as f64 * scale) as i32, (img.h as f64 * scale) as i32)
        };
        let thumb = if scale >= 1.0 {
            let mut t = Bitmap::new(tw, th);
            t.draw(&img, 0, 0, BlitOpts { size: Some((tw, th)), ..Default::default() });
            t
        } else {
            imgproc::resize_area(&img, tw, th)
        };
        sheet.draw(&thumb, x + (max_w - tw) / 2, y + (thumb_h - th) / 2, BlitOpts::default());
        let rel = p.strip_prefix(dir).unwrap_or(p).to_string_lossy().into_owned();
        let name = if font.width(&rel) > max_w {
            p.file_name().unwrap().to_string_lossy().into_owned()
        } else {
            rel
        };
        font.draw(&mut sheet, x, y + thumb_h + 2, &name, rgb(240, 230, 200));
        let ok = info.colors <= 256;
        let col = if ok { rgb(160, 200, 150) } else { rgb(255, 90, 80) };
        font.draw(
            &mut sheet,
            x,
            y + thumb_h + 2 + font.line_h,
            &format!("{}x{}  {} col", info.w, info.h, info.colors),
            col,
        );
    }
    sheet.save_png(out)?;
    println!("{} images, contact sheet written to {}", files.len(), out.display());
    Ok(())
}

/// Checks a game's `assets/` directory against the rules of §20.
fn cmd_check(dir: &Path) -> Result<()> {
    let files = pngs_below(dir);
    let mut violations = Vec::new();
    let mut costume_frames: HashMap<PathBuf, HashMap<String, (i32, i32)>> = HashMap::new();
    for p in &files {
        let rel = p.strip_prefix(dir).unwrap_or(p);
        let kind =
            rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        let (_, info) = match imgproc::inspect(p) {
            Ok(x) => x,
            Err(e) => {
                violations.push(format!("{}: {e:#}", rel.display()));
                continue;
            }
        };
        let mut bad = |msg: String| violations.push(format!("{}: {msg}", rel.display()));
        if info.colors > 256 {
            bad(format!("{} colours (max 256)", info.colors));
        }
        if !info.indexed {
            bad("not an indexed PNG".into());
        }
        if info.partial_alpha {
            bad("alpha is not binary".into());
        }
        let size = (info.w, info.h);
        match kind.as_str() {
            "backgrounds" => {
                if ![(320, 160), (480, 160), (400, 160)].contains(&size) {
                    bad(format!("background is {}x{} (320x160, 400x160 or 480x160)", info.w, info.h));
                }
                if info.has_transparency {
                    bad("background has transparent pixels".into());
                }
            }
            "items" if size != (30, 30) => bad(format!("icon is {}x{} (30x30)", info.w, info.h)),
            "portraits" if size != (24, 20) => bad(format!("portrait is {}x{} (24x20)", info.w, info.h)),
            "costumes" => {
                let cdir = p.parent().unwrap().to_path_buf();
                let sizes = costume_frames.entry(cdir.clone()).or_insert_with(|| costume_sheet_sizes(&cdir));
                let file = p.file_name().unwrap().to_string_lossy().into_owned();
                let fh = match sizes.get(&file) {
                    Some(&(fw, fh)) => {
                        if info.h != fh || info.w % fw != 0 {
                            bad(format!("{}x{} does not fit frameSize {fw}x{fh}", info.w, info.h));
                        }
                        fh
                    }
                    None => info.h,
                };
                if !(20..=72).contains(&fh) {
                    bad(format!("figure frame is {fh} px high (20..72)"));
                }
            }
            // (animation strips may be wider than a room, so only the height is limited)
            "objects" if info.h > 160 => {
                bad(format!("object image {}x{} taller than a room", info.w, info.h))
            }
            _ => {}
        }
    }
    for v in &violations {
        println!("{v}");
    }
    println!("{} images checked, {} violation(s)", files.len(), violations.len());
    if !violations.is_empty() {
        std::process::exit(1);
    }
    Ok(())
}

/// Sheet file → frame size, read from a costume.json.
fn costume_sheet_sizes(dir: &Path) -> HashMap<String, (i32, i32)> {
    let mut m = HashMap::new();
    let Ok(text) = std::fs::read_to_string(dir.join("costume.json")) else { return m };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return m };
    if let Some(anims) = v["animations"].as_object() {
        for a in anims.values() {
            if let (Some(sheet), Some(fs)) = (a["sheet"].as_str(), a["frameSize"].as_array())
                && let (Some(w), Some(h)) =
                    (fs.first().and_then(|v| v.as_i64()), fs.get(1).and_then(|v| v.as_i64()))
            {
                m.insert(sheet.to_string(), (w as i32, h as i32));
            }
        }
    }
    m
}
