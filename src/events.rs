#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) enum LogLevel {
    Info,
    Warn,
    Error,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum DownloadPhase {
    Manifest,
    VersionJson,
    ClientJar,
    Libraries,
    Natives,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) enum LauncherEvent {
    StepChanged {
        step: u32,
        total: u32,
        title: &'static str,
    },
    Log {
        level: LogLevel,
        message: String,
    },
    PhaseFilesProgress {
        phase: DownloadPhase,
        completed_files: u32,
        total_files: u32,
    },
    DownloadStarted {
        phase: DownloadPhase,
        file: String,
        url: String,
    },
    DownloadProgress {
        phase: DownloadPhase,
        file: String,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    DownloadFinished {
        phase: DownloadPhase,
        file: String,
        skipped: bool,
    },
    Cancelled,
    Error {
        message: String,
    },
}
