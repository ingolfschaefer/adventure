//! Command line options.

use anyhow::{Result, bail};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Options {
    pub game_dir: PathBuf,
    pub dev: bool,
    pub scale: usize,
    pub mute: bool,
    pub load: Option<String>,
    pub resume: bool,
    pub headless: bool,
    pub test: Option<String>,
    pub shot: Option<PathBuf>,
    pub room: Option<String>,
    pub state: Option<PathBuf>,
    /// Number of logic ticks to simulate before `--shot` renders.
    pub ticks: u32,
    /// Headless `--shot --dev`: which dev tool to show (inspector, editor, audio or console).
    pub dev_tab: Option<String>,
    /// Windowed smoke test: quit after this many frames.
    pub quit_after: Option<u32>,
    /// Mouse position for `--shot` (hover tests).
    pub mouse: Option<(i32, i32)>,
    /// Left clicks (screen coordinates) given before `--shot` simulates its ticks.
    pub clicks: Vec<(i32, i32)>,
    /// Writes the game's definitions (from its scripts) as `defs.json` (for builds without scripts).
    pub export_defs: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            game_dir: PathBuf::from("games/wabbel"),
            dev: false,
            scale: 3,
            mute: false,
            load: None,
            resume: false,
            headless: false,
            test: None,
            shot: None,
            room: None,
            state: None,
            ticks: 1,
            dev_tab: None,
            quit_after: None,
            mouse: None,
            clicks: Vec::new(),
            export_defs: None,
        }
    }
}

pub const USAGE: &str = "\
usage: gaukler <game-dir> [--dev] [--scale N] [--mute]
                          [--load <slot>] [--resume]
       gaukler <game-dir> --headless --test <name>
       gaukler <game-dir> --headless --shot <file.png> [--room <id>] [--state <file.json>] [--ticks N]
                          [--mouse X,Y] [--click X,Y]... [--dev [--dev-tab inspector|editor|audio|console]]
       gaukler <game-dir> --headless --export-defs <defs.json>";

impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Options> {
        let mut o = Options::default();
        let mut it = args.into_iter().skip(1);
        let mut have_dir = false;
        while let Some(a) = it.next() {
            let mut val = |name: &str| -> Result<String> {
                match it.next() {
                    Some(v) => Ok(v),
                    None => bail!("{name} needs a value\n{USAGE}"),
                }
            };
            match a.as_str() {
                "--dev" => o.dev = true,
                "--scale" => o.scale = val("--scale")?.parse()?,
                "--mute" => o.mute = true,
                "--load" => o.load = Some(val("--load")?),
                "--resume" => o.resume = true,
                "--headless" => o.headless = true,
                "--test" => o.test = Some(val("--test")?),
                "--shot" => o.shot = Some(val("--shot")?.into()),
                "--room" => o.room = Some(val("--room")?),
                "--state" => o.state = Some(val("--state")?.into()),
                "--ticks" => o.ticks = val("--ticks")?.parse()?,
                "--dev-tab" => o.dev_tab = Some(val("--dev-tab")?),
                "--export-defs" => o.export_defs = Some(val("--export-defs")?.into()),
                "--quit-after" => o.quit_after = Some(val("--quit-after")?.parse()?),
                "--mouse" => o.mouse = Some(point("--mouse", &val("--mouse")?)?),
                "--click" => o.clicks.push(point("--click", &val("--click")?)?),
                "-h" | "--help" => bail!("{USAGE}"),
                s if s.starts_with("--") => bail!("unknown option {s}\n{USAGE}"),
                s => {
                    if have_dir {
                        bail!("more than one game directory given\n{USAGE}");
                    }
                    o.game_dir = PathBuf::from(s);
                    have_dir = true;
                }
            }
        }
        if (o.test.is_some() || o.shot.is_some() || o.export_defs.is_some()) && !o.headless {
            o.headless = true;
        }
        Ok(o)
    }
}

/// `X,Y` of an option.
fn point(name: &str, v: &str) -> Result<(i32, i32)> {
    let parse = |s: &str| s.trim().parse().map_err(|_| anyhow::anyhow!("{name} X,Y: bad number '{s}'"));
    match v.split_once(',') {
        Some((x, y)) => Ok((parse(x)?, parse(y)?)),
        None => bail!("{name} X,Y"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flags() {
        let o = Options::parse(
            ["gaukler", "games/x", "--dev", "--scale", "4", "--shot", "a.png", "--click", "3, 4"]
                .map(String::from),
        )
        .unwrap();
        assert_eq!(o.game_dir, PathBuf::from("games/x"));
        assert!(o.dev && o.headless);
        assert_eq!(o.scale, 4);
        assert_eq!(o.clicks, [(3, 4)]);
        assert!(Options::parse(["gaukler", "--mouse", "3"].map(String::from)).is_err());
    }
}
