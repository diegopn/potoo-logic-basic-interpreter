struct Database {
    directory: String,
    fields: Vec<(String, usize)>,
    file: Option<String>,
    records: Option<Records>,
    order: Option<Vec<String>>,
    view: std::cell::OnceCell<Vec<usize>>,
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
    let mut tracked = InterruptTrackingHost { inner: host, interrupted: false };
    let result = execute_program(&program, &mut tracked, &mut window, &mut memories, &mut databases);
    let interrupted = tracked.interrupted;
    let cleanup = close_open_databases(&mut databases, &mut tracked);
    let cleanup_interrupted = tracked.interrupted;
    match result {
        Err(mut error) => {
            error.stopped |= interrupted;
            Err(error)
        },
        Ok(window_open) => {
            cleanup.map_err(|message| Error {
                line: last_line,
                message,
                stopped: cleanup_interrupted,
            })?;
            Ok(window_open.then_some(window))
        }
    }
}

struct InterruptTrackingHost<'a> {
    inner: &'a mut dyn Host,
    interrupted: bool,
}

impl InterruptTrackingHost<'_> {
    fn record<T>(&mut self, result: io::Result<T>) -> io::Result<T> {
        self.interrupted |= result.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::Interrupted);
        result
    }
}

impl Host for InterruptTrackingHost<'_> {
    fn request(&mut self, request: Request<'_>) -> io::Result<Option<HostValue>> {
        let result = self.inner.request(request);
        self.record(result)
    }
    fn window_changed(&mut self, window: &Window) -> io::Result<()> {
        let result = self.inner.window_changed(window);
        self.record(result)
    }
    fn checkpoint(&mut self, line: usize) -> io::Result<()> {
        let result = self.inner.checkpoint(line);
        self.record(result)
    }
    fn checkpoint_source(&mut self, path: Option<&str>, line: usize) -> io::Result<()> {
        let result = self.inner.checkpoint_source(path, line);
        self.record(result)
    }
    fn save_memories(&mut self, path: &str, snapshot: &Snapshot) -> io::Result<()> {
        let result = self.inner.save_memories(path, snapshot);
        self.record(result)
    }
    fn load_memories(&mut self, path: &str) -> io::Result<Option<Snapshot>> {
        let result = self.inner.load_memories(path);
        self.record(result)
    }
    fn load_program(&mut self, path: &str) -> io::Result<String> {
        let result = self.inner.load_program(path);
        self.record(result)
    }
    fn open_database(&mut self, directory: &str, file: &str, fields: &[(String, usize)]) -> io::Result<Records> {
        let result = self.inner.open_database(directory, file, fields);
        self.record(result)
    }
    fn save_database(&mut self, directory: &str, file: &str, records: &Records) -> io::Result<()> {
        let result = self.inner.save_database(directory, file, records);
        self.record(result)
    }
    fn close_database(&mut self, directory: &str, file: &str) -> io::Result<()> {
        let result = self.inner.close_database(directory, file);
        self.record(result)
    }
}
