//! `edtconv`: the old name of the converter, kept so scripts and project instructions keep working.
//! Same commands as `1C_Studio_cli convert …` (and `1C_Converter_cli`).
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    onec_convert::main()
}
