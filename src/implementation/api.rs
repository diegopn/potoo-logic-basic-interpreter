struct Database {
    directory: String,
    fields: Vec<(String, usize)>,
    file: Option<String>,
    records: Option<Records>,
    order: Option<Vec<String>>,
    current: Record,
}

type Databases = HashMap<String, Database>;

/// A source or execution error associated with a physical line of the program.
#[derive(Debug)]
pub struct Error {
    line: usize,
    message: String,
    stopped: bool,
}

impl Error {
    pub(crate) fn new(line: usize, message: String) -> Self {
        Self {
            line,
            message,
            stopped: false,
        }
    }

    fn from_io(line: usize, context: &str, cause: io::Error) -> Self {
        let stopped = cause.kind() == io::ErrorKind::Interrupted;
        Self {
            line,
            message: format!("{context}: {cause}"),
            stopped,
        }
    }

    /// Returns the one-based source line, including for commands after a semicolon.
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns whether the host interrupted this execution.
    pub fn was_stopped(&self) -> bool {
        self.stopped
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}

/// Executes a program, using the supplied callback for `EntraTexto`.
///
/// Returns the text window at exhaustion or `FimPrograma`, and `None` when
/// `FimJanela` closes it. The callback receives the prompt and current window.
pub fn run(
    source: &str,
    read_text: impl FnMut(&str, &Window) -> io::Result<String>,
) -> Result<Option<Window>, Error> {
    let mut host = CallbackHost(read_text);
    run_with_host(source, &mut host)
}

/// Executes a program with host-provided input, graphics, files, and data services.
pub fn run_with_host(source: &str, host: &mut dyn Host) -> Result<Option<Window>, Error> {
    let program = syntax::parse(source)?;
    let mut window = Window::default();
    let mut memories = HashMap::new();
    memories.insert("RETORNO".to_owned(), Value::Text(String::new()));
    let mut databases = HashMap::new();
    let last_line = program.last().map_or(1, |statement| statement.line);
    let result = execute_program(&program, host, &mut window, &mut memories, &mut databases);
    let cleanup = close_open_databases(&mut databases, host);
    match result {
        Err(error) => Err(error),
        Ok(window_open) => {
            cleanup.map_err(|message| Error {
                line: last_line,
                message,
                stopped: false,
            })?;
            Ok(window_open.then_some(window))
        }
    }
}
