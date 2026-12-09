set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# Lista las recetas disponibles
default:
    @just --list

# Formatea el código
fmt:
    cargo fmt --all

# Lo mismo que ejecuta la CI: formato, clippy y pruebas
check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo nextest run --workspace
    cargo test --workspace --doc

# Solo las pruebas
test:
    cargo nextest run --workspace

# Licencias, avisos de seguridad y fuentes de dependencias
deny:
    cargo deny check

# Cobertura (informe en terminal)
coverage:
    cargo llvm-cov nextest --workspace

# Ejecuta el binario: just run --version
run *args:
    cargo run -p debtscope-cli -- {{args}}

# Comprueba las herramientas necesarias
doctor:
    rustc --version
    cargo --version
    git --version
    cargo nextest --version
    cargo deny --version
