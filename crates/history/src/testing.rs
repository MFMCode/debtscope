//! Repositorios sintéticos para pruebas: fechas, autores y configuración fijos,
//! sin depender del reloj, de la identidad ni de la configuración del usuario.
//!
//! Las funciones hacen `panic` si `git` falla: son ayudantes de prueba.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

use crate::NULL_DEVICE;

/// Autor: `(nombre, email)`.
pub type Who = (&'static str, &'static str);

/// Repositorio de Git en un directorio temporal.
#[derive(Debug)]
pub struct TestRepo {
    dir: TempDir,
}

impl TestRepo {
    /// Crea un repositorio vacío con la rama `main`.
    pub fn init() -> Self {
        let repo = Self {
            dir: TempDir::new().expect("directorio temporal"),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        repo.git(&["config", "core.autocrlf", "false"]);
        repo.git(&["config", "core.hooksPath", NULL_DEVICE]);
        repo
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Escribe un archivo, creando las carpetas necesarias.
    pub fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.path().join(relative);
        fs::create_dir_all(path.parent().expect("ruta con carpeta")).expect("crear carpetas");
        fs::write(path, content).expect("escribir archivo");
    }

    pub fn remove(&self, relative: &str) {
        fs::remove_file(self.path().join(relative)).expect("borrar archivo");
    }

    /// Mueve un archivo; Git detecta el renombrado al confirmar.
    pub fn rename(&self, from: &str, to: &str) {
        let target = self.path().join(to);
        fs::create_dir_all(target.parent().expect("ruta con carpeta")).expect("crear carpetas");
        fs::rename(self.path().join(from), target).expect("mover archivo");
    }

    /// Confirma todo el árbol de trabajo con la misma fecha de autor y de commit.
    /// Devuelve el id del commit.
    pub fn commit(&self, time: i64, who: Who, message: &str) -> String {
        self.commit_with_dates(time, time, who, message)
    }

    /// Confirma lo que ya está en el índice, sin añadir el árbol de trabajo. Sirve para
    /// entradas que no existen en disco, como un submódulo.
    pub fn commit_index(&self, time: i64, who: Who, message: &str) -> String {
        let mut command = self.command(&["commit", "-q", "--allow-empty", "-m", message]);
        set_identity(&mut command, who, time, time);
        run(&mut command);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Como [`commit`](Self::commit) con fechas de autor y de commit distintas.
    pub fn commit_with_dates(
        &self,
        author_time: i64,
        committer_time: i64,
        who: Who,
        message: &str,
    ) -> String {
        self.git(&["add", "-A"]);
        let mut command = self.command(&["commit", "-q", "--allow-empty", "-m", message]);
        set_identity(&mut command, who, author_time, committer_time);
        run(&mut command);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Fusiona `branch` en la rama actual con un commit de merge.
    pub fn merge(&self, time: i64, who: Who, branch: &str) -> String {
        let mut command = self.command(&["merge", "-q", "--no-ff", "-m", "merge", branch]);
        set_identity(&mut command, who, time, time);
        run(&mut command);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Clon superficial (`--depth`) de este repositorio, en otro directorio temporal.
    pub fn shallow_clone(&self, depth: u32) -> Self {
        self.clone_with(&["--depth", &depth.to_string()])
    }

    /// Clon parcial sin blobs (`--filter=blob:none`) ni árbol de trabajo. Este
    /// repositorio debe permitir filtros: `uploadpack.allowFilter`.
    pub fn partial_clone(&self) -> Self {
        self.clone_with(&["--no-checkout", "--filter=blob:none"])
    }

    fn clone_with(&self, options: &[&str]) -> Self {
        let clone = Self {
            dir: TempDir::new().expect("directorio temporal"),
        };
        let url = file_url(self.path());
        let mut command = clone.command(&["clone", "-q"]);
        command.args(options).arg(url).arg(".");
        run(&mut command);
        clone
    }

    /// Ejecuta `git` y devuelve su salida sin el salto de línea final.
    pub fn git(&self, args: &[&str]) -> String {
        let output = run(&mut self.command(args));
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string()
    }

    /// Ejecuta `git` sin exigir que termine bien.
    pub fn git_unchecked(&self, args: &[&str]) {
        let _ = self.command(args).output();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .current_dir(self.path())
            .args(args)
            .env("GIT_CONFIG_GLOBAL", NULL_DEVICE)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("LC_ALL", "C")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .stdin(Stdio::null());
        command
    }
}

/// URL `file://` de una carpeta; en Windows, `file:///C:/ruta`.
fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') {
        format!("file://{text}")
    } else {
        format!("file:///{text}")
    }
}

fn set_identity(command: &mut Command, who: Who, author_time: i64, committer_time: i64) {
    command
        .env("GIT_AUTHOR_NAME", who.0)
        .env("GIT_AUTHOR_EMAIL", who.1)
        .env("GIT_COMMITTER_NAME", who.0)
        .env("GIT_COMMITTER_EMAIL", who.1)
        .env("GIT_AUTHOR_DATE", format!("{author_time} +0000"))
        .env("GIT_COMMITTER_DATE", format!("{committer_time} +0000"));
}

fn run(command: &mut Command) -> Output {
    let output = command
        .output()
        .expect("no se pudo ejecutar git: ¿está instalado y en el PATH?");
    assert!(
        output.status.success(),
        "git {:?} falló: {}",
        command.get_args().collect::<Vec<_>>(),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}
