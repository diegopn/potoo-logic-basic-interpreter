use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "logic-basic-storage-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn run(&self, source: &str) -> Output {
        let program = self.0.join("program.lbc");
        fs::write(&program, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_potoo-logic-basic"))
            .arg(program)
            .output()
            .unwrap()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(output: &Output) -> &str {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::str::from_utf8(&output.stdout).unwrap()
}

fn assert_unchanged(path: &Path, bytes: &[u8]) {
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn memories_round_trip_and_merge_across_runs() {
    let directory = Directory::new();
    let saved = directory.run(
        "Memoria Nome, Lista(3), Numero\nNome = \"João\"\nLista(1) = \"ação\"\nNumero = 12,5\nGravaMemoria \"estado\"\nFimPrograma",
    );
    success(&saved);
    let loaded = directory.run(
        "Memoria Nome, Lista(3), Numero, Outro\nNome = \"antes\"\nOutro = \"mantido\"\nCarregaMemoria \"ausente\"\nEscreva Nome, \"|\", Outro\nCarregaMemoria \"estado\"\nEscreva Nome, \"|\", Lista(1), \"|\", Numero, \"|\", Outro\nFimPrograma",
    );
    assert_eq!(success(&loaded), "antes|mantido\nJoão|ação|12,5|mantido\n");
}

#[test]
fn database_round_trips_and_rejects_a_different_schema() {
    let directory = Directory::new();
    let saved = directory.run(
        "BD Alunos \".\"\n\"Nome\", 20\nFimBD\nAbreBD Alunos \"turma\"\nAlunos.Nome = \"Ada\"\nAdicionaRegistro Alunos\nFechaBD Alunos\nFimPrograma",
    );
    success(&saved);
    let loaded = directory.run(
        "Memoria Total\nBD Alunos \".\"\n\"Nome\", 20\nFimBD\nAbreBD Alunos \"turma\"\nTotal = TotalRegistros Alunos\nLeRegistro Alunos 0\nEscreva Total, \"|\", Alunos.Nome\nFechaBD Alunos\nFimPrograma",
    );
    assert_eq!(success(&loaded), "1|Ada\n");
    let original = fs::read(directory.file("turma.LBA")).unwrap();
    let mismatch =
        directory.run("BD Alunos \".\"\n\"Nome\", 10\nFimBD\nAbreBD Alunos \"turma\"\nFimPrograma");
    assert!(!mismatch.status.success());
    assert_unchanged(&directory.file("turma.LBA"), &original);
}

#[test]
fn unknown_files_are_never_overwritten() {
    let directory = Directory::new();
    let foreign = b"existing file";
    fs::write(directory.file("estado"), foreign).unwrap();
    let result = directory.run("Memoria X\nX = 1\nGravaMemoria \"estado\"");
    assert!(!result.status.success());
    assert_unchanged(&directory.file("estado"), foreign);

    fs::write(directory.file("dados.LBA"), foreign).unwrap();
    let result = directory.run("BD Dados \".\"\n\"Nome\", 10\nFimBD\nAbreBD Dados \"dados\"");
    assert!(!result.status.success());
    assert_unchanged(&directory.file("dados.LBA"), foreign);
}

#[test]
fn visual_operations_report_the_missing_graphical_host() {
    let directory = Directory::new();
    let result = directory.run("Fundo = \"fundo.bmp\"");
    assert!(!result.status.success());
    let message = String::from_utf8_lossy(&result.stderr);
    assert!(message.contains("Background") && message.contains("host implementation"));
}

#[test]
fn saved_memories_can_be_replaced_but_corrupt_files_are_preserved() {
    let directory = Directory::new();
    let result = directory.run(
        "Memoria X\nX = 1\nGravaMemoria \"estado\"\nX = 2\nGravaMemoria \"estado\"\nX = 0\nCarregaMemoria \"estado\"\nEscreva X\nFimPrograma",
    );
    assert_eq!(success(&result), "2\n");
    let path = directory.file("estado");
    let mut corrupt = fs::read(&path).unwrap();
    corrupt.truncate(corrupt.len() - 1);
    fs::write(&path, &corrupt).unwrap();
    for command in ["CarregaMemoria \"estado\"", "GravaMemoria \"estado\""] {
        let result = directory.run(command);
        assert!(!result.status.success());
        assert_unchanged(&path, &corrupt);
    }
}
