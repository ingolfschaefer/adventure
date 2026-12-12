use gaukler::cli::Options;

fn main() {
    let opts = match Options::parse(std::env::args()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let code =
        if opts.headless { gaukler::headless::run(&opts) } else { gaukler::runner::run(opts).map(|_| 0) };
    match code {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("error: {e:#}");
            std::process::exit(1);
        }
    }
}
