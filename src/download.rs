use smol::channel::{Receiver, Sender, unbounded};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::{env, thread};

pub struct Job {
    pub url: String,
    /// modo, resolução, codec, contêiner, formato de áudio, bitrate
    pub sel: [usize; 6],
    pub playlist: bool,
    pub folder: PathBuf,
    pub list: Option<PathBuf>,
    pub cookies: Option<PathBuf>,
}

pub enum Event {
    Progress(f32, String),
    Done,
    Failed(String),
}

pub fn folder() -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn start(job: Job) -> Receiver<Event> {
    let (tx, rx) = unbounded();
    thread::spawn(move || {
        let end = match run(job, &tx) {
            Ok(()) => Event::Done,
            Err(error) => Event::Failed(error),
        };
        let _ = tx.send_blocking(end);
    });
    rx
}

fn run(job: Job, tx: &Sender<Event>) -> Result<(), String> {
    // yt-dlp, ffmpeg e deno ficam na mesma pasta do executável
    let bin = env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
    let local = bin.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
    let mut cmd = Command::new(if local.exists() { local } else { "yt-dlp".into() });

    // o Deno do .venv precisa estar no PATH do yt-dlp
    let old = env::var_os("PATH").unwrap_or_default();
    if let Ok(path) = env::join_paths(std::iter::once(bin).chain(env::split_paths(&old))) {
        cmd.env("PATH", path);
    }
    cmd.env("PYTHONUTF8", "1")
        // velocidade: 8 fragmentos em paralelo e retomada automática
        .args(["--newline", "-N", "8", "--http-chunk-size", "10M"])
        .args(["--retries", "10", "--fragment-retries", "10"])
        .args(["--windows-filenames", "--trim-filenames", "150", "--embed-metadata"])
        .args(["--progress-template",
            "download:@%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s"])
        .arg("-P").arg(&job.folder);

    let [mode, quality, codec, container, audio, bitrate] = job.sel;
    cmd.arg(if job.playlist { "--yes-playlist" } else { "--no-playlist" });
    cmd.args(["-o", if mode == 3 { "%(title)s [%(id)s].f%(format_id)s.%(ext)s" }
        else { "%(title)s [%(id)s].%(ext)s" }]);
    if let Some(file) = &job.cookies {
        cmd.arg("--cookies").arg(file);
    }
    if mode == 1 {
        let format = ["mp3", "m4a", "opus", "flac", "wav", "best"][audio];
        let source = match audio { 1 => "ba[ext=m4a]/ba/b", 2 => "ba[acodec=opus]/ba/b", _ => "ba/b" };
        let rate = ["0", "320K", "192K", "128K"][bitrate];
        cmd.args(["-f", source, "-x", "--audio-format", format, "--audio-quality", rate]);
    } else {
        let webm = mode != 3 && container == 2;
        let format = match (mode, webm) {
            (0, false) => "bv*+ba/b",
            (0, true) => "bv*[ext=webm]+ba[ext=webm]/b[ext=webm]",
            (2, false) => "bv/bv*",
            (2, true) => "bv[ext=webm]/bv*[ext=webm]",
            _ => "bv,ba",
        };
        let res = ["res", "res:2160", "res:1440", "res:1080", "res:720", "res:480"][quality];
        // WebM não aceita H.264
        let codec = if webm && codec == 1 { 2 } else { codec };
        let mut sort = match ["", "h264", "vp9", "av01"][codec] {
            "" => format!("{res},fps"),
            c => format!("vcodec:{c},{res},fps"),
        };
        if mode == 0 && container == 0 {
            sort.push_str(",acodec:aac");
        }
        cmd.args(["-f", format, "-S", &sort]);
        if mode != 3 {
            let ext = ["mp4", "mkv", "webm"][container];
            cmd.args(["--merge-output-format", ext, "--remux-video", ext]);
        }
    }
    if let Some(file) = &job.list {
        cmd.arg("-a").arg(file);
    }
    if !job.url.is_empty() {
        cmd.arg("--").arg(&job.url);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);

    let mut child = cmd.spawn().map_err(|_| "yt-dlp não encontrado. Reinstale o aplicativo.")?;
    let stderr = child.stderr.take().unwrap();
    let errors = thread::spawn(move || {
        BufReader::new(stderr).lines().map_while(Result::ok)
            .filter(|l| l.starts_with("ERROR:")).last()
    });
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(data) = line.strip_prefix('@') {
            let mut parts = data.split('|').map(str::trim);
            let percent = parts.next().unwrap_or("").trim_end_matches('%').parse().unwrap_or(0.0);
            let speed = parts.next().unwrap_or("");
            let eta = parts.next().unwrap_or("");
            let text = format!("{percent:.0}% a {speed}, faltam {eta}");
            let _ = tx.send_blocking(Event::Progress(percent, text));
        } else if line.starts_with("[Merger]") || line.starts_with("[ExtractAudio]") {
            let _ = tx.send_blocking(Event::Progress(100.0, "Finalizando com ffmpeg…".into()));
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let error = errors.join().ok().flatten();
    if status.success() { Ok(()) } else { Err(error.unwrap_or("O download falhou.".into())) }
}
