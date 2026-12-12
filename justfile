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
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo nextest run --workspace --all-features --no-fail-fast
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

# Regenera la referencia de tokei del corpus (requiere tokei 15.0.0)
oracle-refresh:
    tokei crates/scan/tests/oracle/corpus --output json > crates/scan/tests/oracle/tokei.json

# Benchmark de --jobs y del recorrido; con DEBTSCOPE_BENCH_PATH=<ruta> mide un árbol real
bench:
    cargo bench -p debtscope-scan
    cargo bench -p debtscope-core --bench history

# Compara el conteo con tokei en vivo sobre una ruta: just oracle <ruta>
oracle path:
    ORACLE_PATH="{{path}}" cargo test -p debtscope-scan --test oracle live_comparison_with_tokei -- --ignored --nocapture

# Compara las dependencias con `cargo metadata` y `npm ls` en vivo sobre una ruta: just oracle-deps <ruta>
oracle-deps path:
    ORACLE_PATH="{{path}}" cargo test -p debtscope-deps --test oracle live_ -- --ignored --nocapture

# Comprueba que cada prueba citada en un informe existe: just verify-names openspec/changes/fase-4/verify-report.md
verify-names report:
    python3 scripts/check-verify-report.py {{report}}

# Pruebas del script de empaquetado de las releases
package-test:
    python3 -m unittest scripts/test_package_release.py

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

# Compara los 10 archivos con más commits con `git log --name-only`: just oracle-history <ruta>
oracle-history path:
    ORACLE_PATH="{{path}}" cargo test -p debtscope-cli --test history_oracle live_history_comparison -- --ignored --nocapture

# Repite la matriz de gramáticas de la CI: cada una sola y ninguna (clippy y pruebas)
[unix]
grammars:
    for f in none rust python typescript javascript java kotlin swift; do \
      g=$([ "$f" = none ] && echo "" || echo "$f"); \
      echo "== $f"; \
      cargo clippy --all-targets -p debtscope-structure -p debtscope-scan -p debtscope-cli --no-default-features --features "$g" -- -D warnings || exit 1; \
      cargo nextest run --no-fail-fast -p debtscope-structure -p debtscope-scan -p debtscope-cli --no-default-features --features "$g" || exit 1; \
    done

# Tamaño del binario y tiempo de compilación por gramática (compila desde cero 20 veces)
sizes:
    python3 scripts/grammar-sizes.py

# Compara los adaptadores git y gix sobre un repositorio: just differential <ruta>
differential path:
    ORACLE_PATH="{{path}}" cargo test -p debtscope-history --features gix,testing --test differential live_differential_comparison --release -- --ignored --nocapture
