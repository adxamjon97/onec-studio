//! `1studio`: the window; `1studio <command> …` (base, release, convert, check, read, mcp) is the command line,
//! the same as `1studio-cli`.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
unsafe extern "system" {
    fn AttachConsole(pid: u32) -> i32;
}

fn main() {
    onestudio::app::started();
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let first = args.get(1).and_then(|a| a.to_str());
    if onestudio::is_cli(first) {
        // a window program on Windows has no console: print into the one it was started from
        #[cfg(windows)]
        unsafe {
            AttachConsole(u32::MAX);
        }
        std::process::exit(onestudio_cli::run(args));
    }
    let words: Vec<String> = args.iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let parsed = match onestudio::app::Args::parse(&words) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("1studio: {e}\nКоманды без окна: 1studio help");
            std::process::exit(2);
        }
    };
    if let Err(e) = onestudio::app::run(parsed) {
        let e = e.to_string();
        // no OpenGL 2 on Windows (VM, remote desktop): once more, drawn through Direct3D (a new process: one
        // event loop per process)
        if cfg!(windows) && onestudio::app::no_opengl(&e) && std::env::var_os(onestudio::app::RENDERER).is_none() {
            eprintln!("1studio: нет OpenGL 2 ({e}), открываю через Direct3D");
            if let Ok(exe) = std::env::current_exe() {
                let code = std::process::Command::new(exe)
                    .args(&args[1..])
                    .env(onestudio::app::RENDERER, "wgpu")
                    .status()
                    .map(|s| s.code().unwrap_or(1))
                    .unwrap_or(1);
                std::process::exit(code);
            }
        }
        eprintln!("1studio: окно не открылось: {e}");
        std::process::exit(1);
    }
}
