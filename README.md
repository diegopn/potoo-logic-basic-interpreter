
Official CI and release builds target Linux x86_64 and Windows x86_64. macOS is no longer supported. Any macOS archives or instructions below refer to historical releases only.
<p align="center">
  <img src="https://diegopn.github.io/potoo-site/src/assets/images/language-interpreter-icon.svg?v=1c651ca7" alt="Potoo IDE language interpreter icon" width="120" />
</p>

<h1 align="center">Logic Basic Interpreter</h1>

<p align="center">An independent Rust interpreter library and CLI for the Logic Basic 7.0 language.</p>

<p align="center">
  <a href="https://github.com/diegopn/potoo-logic-basic-interpreter/releases/latest">Download</a> ·
  <a href="https://diegopn.github.io/potoo-site/">Website</a> ·
  <a href="https://diegopn.github.io/potoo-site/manual/logic-basic/">User manual</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://doc.rust-lang.org/cargo/"><img alt="Cargo" src="https://img.shields.io/badge/Cargo-DEA584?style=for-the-badge&logo=rust&logoColor=white"></a>
  <img alt="Rust library" src="https://img.shields.io/badge/Rust_library-4A86CF?style=for-the-badge">
  <img alt="CLI" src="https://img.shields.io/badge/CLI-6A4C93?style=for-the-badge">
</p>

Run documented Logic Basic 7.0 programs from a standalone CLI or embed them in a Rust application.

**Key features**

- Read UTF-8 .lbc source and load relative programs from the command line.
- Use named memories, matrices, expressions, routines, loops, and recursion.
- Handle console text input/output, messages, waits, and random values in the CLI.
- Route interface, graphics, multimedia, memory, and database requests through typed Host operations.
- Supply deterministic random values and other runtime services from an embedding host.


Logic Basic 7.0 is a beginner-oriented BASIC programming language. This project targets the command language documented in the 7.0 manual; it does not claim compatibility with other releases or configurable profiles. Visual and environment-dependent operations are exposed as typed `Host` requests for an embedding application to implement.

The available introductory manual mentions a database function named `Entre`, but does not define its call syntax or argument rules. That function is not included in the implemented subset.

## Original language references

- [Curso Básico de Logic Basic 7.0, Eleusmário Mariano Rabelo](https://pt.scribd.com/document/420235581/Manual-do-Logic-Basic) — primary reference for the documented language.
- [Potoo IDE Logic Basic manual](https://diegopn.github.io/potoo-site/manual/logic-basic/) — supplemental reference for using Logic Basic in Potoo IDE.

## Compatibility scope and limits

The compatibility target is the documented Logic Basic 7.0 command language in the primary reference above. The original manual describes a Windows-oriented BASIC programming language. A verified Logic Basic 7.0 runtime or original fixture is not available for differential testing, so undocumented behavior is not presented as confirmed parity.

- `ReorganizaMemoria` compacts internal memory slots according to the manual. This interpreter addresses memories by name, and its snapshot API exposes named values rather than slot numbers; the command therefore has no observable effect through this language/API. The original allocator's internal behavior is unverified.
- The manual documents zero-based matrix indices and empty contents for unset elements. The local runtime limits each matrix to one million elements. Oversized allocations and failed reservations are reported at the source line.
- `Separe` uses one-based Unicode scalar positions. The manual gives character-based examples but does not define Unicode normalization, grapheme clusters, or legacy encodings.
- The text grid is 27 by 79 cells by default, as documented. Configured dimensions are limited to one million cells. Failed reservations are reported as errors. In this implementation `Escreva` advances one row after each command, clips text at the right edge without wrapping, and reports the resulting cursor through `Host`; the manual does not specify those boundary details, so they have not been compared with the original runtime.
- `Aleatorio` returns an integer in the inclusive range from zero to its argument. The CLI accepts integer maxima through `2^53 - 1` and uses a time/process-seeded generator without a seed command; the original sequence and seeding behavior are not documented. An embedding host can supply deterministic values for tests.
- Recursive routines use an explicit return stack with no fixed language-level depth limit. The manual confirms recursion but does not specify a maximum depth.
- The manual confirms the `.LBA` extension and how `AbreBD` chooses a filename, but does not describe its bytes or record encoding. Hosts receive logical records; physical `.LBA` interoperability is unverified.
- The manual mentions `Entre` as a database-field argument but does not provide a callable signature or argument rules, so this function is not implemented.

See [reference coverage](REFERENCE-COVERAGE.md) for the selected manual, implemented areas, and documented limits.

## Source example

Save this program in a UTF-8 file named `saudacao.lbc`:

```text
Memoria Nome, Pontos
Nome = EntraTexto, "Como você se chama?"
Pontos = 2,5
Pontos += 1
Posicione 2, 4; Escreva "Olá, ", Nome, "!"
Se Pontos = "3,5"
    Posicione 4, 4; Escreva "Pontos: ", Pontos
FimSe
FimPrograma
```

## Development

Use Rust 1.93 or later for local development. Run these commands from the repository root:

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked --all-targets
```

## Standalone command-line runner

Run a source file by passing its path:

```sh
potoo-logic-basic saudacao.lbc
```

The runner reads UTF-8 source files, sends text prompts to standard error, reads `EntraTexto` and `Aguarde` key input from standard input, and prints the final text window to standard output. `Mensagem` is written to standard error. File and execution errors include the source line when available. Legacy source encodings are not decoded.

```sh
potoo-logic-basic --help
```

`CarregaPrograma` resolves relative paths from the main source file's directory and adds the `.lbc` extension when a path has no extension. The CLI provides console input, messages, key waits, timed waits, random numbers, program loading, the program directory, named colors, and the local date and time. The CLI also saves and loads memories and logical databases. Interactive windows, menus, buttons, graphics, multimedia, and printing require a graphical host and report an error in the CLI.

The CLI formats `Data` as `dd/mm/yyyy` and `Hora` as `HH:MM:SS`. Its named colors use the following local RGB palette. The Logic Basic 7.0 manual lists the names but does not specify their numeric values or the date and time formats, so exact compatibility remains unverified.

`Azul` 0000FF, `Vermelho` FF0000, `Verde` 00FF00, `Amarelo` FFFF00, `AzulClaro` 8080FF, `AzulEscuro` 000080, `VermelhoEscuro` 800000, `VerdeEscuro` 008000, `AmareloEscuro` 808000, `Preto` 000000, `Branco` FFFFFF.

Other environment-dependent reserved memories require a host. Embedding hosts continue to supply their own color, date, and time values.

CLI storage paths are relative to the main source file's directory unless absolute. `GravaMemoria` and `CarregaMemoria` use the path as written. `AbreBD` adds `.LBA` when omitted. The CLI stores versioned JSON and refuses to replace unrecognized or damaged files. It does not read or write native Logic Basic memory or database files. Each storage file is limited to 256 MiB. Separate processes must not write the same file concurrently.

## Install a prebuilt runner

The v0.4.0 release provides native CLI packages for Linux x86_64 GNU, Windows x86_64 MSVC, Intel macOS x86_64, and Apple silicon macOS arm64. Download your system's archive and `SHA256SUMS` from the [latest GitHub release](https://github.com/diegopn/potoo-logic-basic-interpreter/releases/latest), then run the matching commands below from the folder containing both files. Each archive contains `potoo-logic-basic` (or `potoo-logic-basic.exe` on Windows) and the repository license. Use the `saudacao.lbc` example documented above, or replace it with your own program.

### Linux x86_64 GNU

```sh
set -euo pipefail
archive="potoo-logic-basic-interpreter-v0.4.0-x86_64-unknown-linux-gnu.tar.gz"
grep -F "  $archive" SHA256SUMS | sha256sum --check -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-logic-basic" "$HOME/.local/bin/potoo-logic-basic"
export PATH="$HOME/.local/bin:$PATH"
potoo-logic-basic saudacao.lbc
```

To keep the command available in new Linux sessions, add the `export PATH="$HOME/.local/bin:$PATH"` line to your shell profile.

### Windows x86_64 MSVC (PowerShell)

```powershell
$archive = "potoo-logic-basic-interpreter-v0.4.0-x86_64-pc-windows-msvc.zip"
$line = Get-Content .\SHA256SUMS | Where-Object { $_.EndsWith("  $archive") } | Select-Object -First 1
if (-not $line) { throw "No SHA256SUMS entry found for $archive" }
$expected = ($line -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $expected) { throw "SHA-256 mismatch for $archive" }
$installDir = Join-Path $env:USERPROFILE ".local\bin"
New-Item -ItemType Directory -Force $installDir | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath $installDir
$exe = Join-Path $installDir "potoo-logic-basic-interpreter-v0.4.0-x86_64-pc-windows-msvc\potoo-logic-basic.exe"
& $exe .\saudacao.lbc
```

To run `potoo-logic-basic.exe` from any folder, add `$env:USERPROFILE\.local\bin\potoo-logic-basic-interpreter-v0.4.0-x86_64-pc-windows-msvc` to your user `Path` environment variable in Windows Settings.

### Intel macOS x86_64

```sh
set -euo pipefail
archive="potoo-logic-basic-interpreter-v0.4.0-x86_64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-logic-basic" "$HOME/.local/bin/potoo-logic-basic"
export PATH="$HOME/.local/bin:$PATH"
potoo-logic-basic saudacao.lbc
```

### Apple silicon macOS arm64

```sh
set -euo pipefail
archive="potoo-logic-basic-interpreter-v0.4.0-aarch64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-logic-basic" "$HOME/.local/bin/potoo-logic-basic"
export PATH="$HOME/.local/bin:$PATH"
potoo-logic-basic saudacao.lbc
```

On macOS, add the `export PATH="$HOME/.local/bin:$PATH"` line to `~/.zprofile` to keep the command available in future sessions.

## Install from source

Install [Rust and Cargo](https://www.rust-lang.org/tools/install) first. This project requires Rust 1.93 or newer.

```sh
git clone --branch main https://github.com/diegopn/potoo-logic-basic-interpreter.git
cd potoo-logic-basic-interpreter
cargo install --path . --locked --bin potoo-logic-basic
```

Cargo installs the executable in its configured binary directory, usually `~/.cargo/bin`. Make sure that directory is on your `PATH`.

To build without installing:

```sh
cargo build --release --locked --bin potoo-logic-basic
```

The executable is written to `target/release/` (`potoo-logic-basic.exe` on Windows).

## Use as a Rust library

Add the interpreter as a path dependency when working from a local checkout:

```toml
[dependencies]
potoo-logic-basic-interpreter = { path = "../potoo-logic-basic-interpreter" }
```

`run` is a small entry point for programs that only need text input and the default text grid:

```rust
use std::io::{self, Write};
use potoo_logic_basic_interpreter::run;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = r#"
Memoria Nome
Nome = EntraTexto, "Como você se chama?"
Escreva "Olá, ", Nome
FimPrograma
"#;

    let window = run(source, |prompt, _window| {
        eprint!("{prompt} ");
        io::stderr().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        if input.ends_with('\n') {
            input.pop();
            if input.ends_with('\r') {
                input.pop();
            }
        }
        Ok(input)
    })?;

    if let Some(window) = window {
        print!("{window}");
    }
    Ok(())
}
```

For IDE integration, implement the public `Host` trait and call `run_with_host(source, &mut host)`. Host requests are typed operations carrying ordered arguments, block rows, and the current `Window`. Implement only the capabilities available in the embedding application. The trait also provides callbacks for text-grid changes and execution checkpoints, plus methods for memory snapshots, loaded programs, and logical database records. Unsupported capabilities return source-located execution errors. `FimJanela` returns `None`; normal completion and `FimPrograma` return the final window.

Visual, media, and printing operations use typed host requests. Memory snapshots and logical database records use the host storage methods. Native `.LBA` database file compatibility is not claimed.

## License

The available author manual is marked all rights reserved. No authenticated Logic Basic 7.0 executable, source code, or separate license terms were available to this project for verification. This independent Rust project is licensed under GPL-3.0-or-later.

## Support

If this interpreter is useful in your work, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Project policies

- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)

## DOI and citation

No Figshare DOI is assigned for this project. Use the repository's [main branch](https://github.com/diegopn/potoo-logic-basic-interpreter/tree/main) as the source.

Suggested reference (ABNT NBR 6023:2018):

> NASCIMENTO, Diego Pereira do. *Logic Basic Interpreter*. 2026. Programa de computador. Disponível em: https://github.com/diegopn/potoo-logic-basic-interpreter/tree/main. Acesso em: 3 dez. 2026.

Nested CarregaPrograma executions use explicit frames and are limited to 64 active programs. Exceeding the limit reports an error.

Alinha fields are limited to one million characters. These per-allocation limits do not bound total process memory or host allocations.
