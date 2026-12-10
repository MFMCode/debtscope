//! Ayudantes compartidos por las pruebas de extremo a extremo: ejecutan el binario.

#![allow(dead_code)]

use std::path::Path;
use std::process::Command;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn run(args: &[&str], cwd: Option<&Path>) -> Run {
    run_with_env(args, cwd, &[])
}

pub fn run_with_env(args: &[&str], cwd: Option<&Path>, envs: &[(&str, &Path)]) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_debtscope"));
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    for (name, value) in envs {
        command.env(name, value);
    }
    let output = command.output().expect("no se pudo ejecutar debtscope");
    Run {
        code: output.status.code().expect("terminó por una señal"),
        stdout: String::from_utf8(output.stdout).expect("salida UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("error UTF-8"),
    }
}
