use crate::MECAB_DIC;
use crate::MECAB_USER_DIC;
use indicatif::ProgressBar;
use once_cell::sync::Lazy;
use std::fs;
use std::io::{BufReader, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use vibrato::tokenizer::worker::Worker;
use vibrato::{Dictionary, Tokenizer};

#[cfg(test)]
mod tests;

/// One token produced by [`mecab_tokenize`].
#[derive(Debug, Clone)]
pub struct MeCabToken {
    pub surface: String,
    pub pos1: String,
    pub pos2: String,
    pub feature: String,
}

static MECAB_TOKENIZER: Lazy<Tokenizer> = Lazy::new(|| get_tokenizer());
static MECAB_WORKER: Lazy<Mutex<Worker>> = Lazy::new(|| Mutex::new(MECAB_TOKENIZER.new_worker()));

const DIC_URL: &str = "https://github.com/daac-tools/vibrato/releases/download/v0.5.0/unidic-cwj-3_1_1+compact-dual.tar.xz";

/// Upper bound on the HTTP request, from sending it to receiving the last byte of the body.
/// Unpacking and renaming afterwards are not covered.
///
/// The deadline belongs here rather than on a watchdog in the caller: a caller-side
/// deadline can only abandon this thread, and `MECAB_TOKENIZER` is a `once_cell` `Lazy`
/// that poisons permanently once its initializer panics -- a download that finishes after
/// being abandoned could never be used.
const DOWNLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

type DicError = Box<dyn std::error::Error + Send + Sync>;

/// Download the dictionary archive and place it under `~/.mecab/dic/`.
///
/// `error_for_status()` matters here: without it an HTTP error response (404 from a moved
/// release asset, 407 from a proxy, a captive-portal login page) is handed straight to the
/// xz decoder, and the failure surfaces as an unrelated "unexpected end of file" instead of
/// the status code that actually explains it.
async fn fetch_and_unpack_dic() -> Result<(), DicError> {
    let client = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()?;
    let body = client
        .get(DIC_URL)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let dic_dir = PathBuf::from(std::env::var("HOME")?).join(".mecab/dic");
    fs::create_dir_all(&dic_dir)?;

    // Unpack into a private staging directory and rename the result into place. Unpacking
    // straight to the destination leaves a half-written dictionary behind if the process
    // dies mid-extraction, and the next start only checks that the path exists -- it would
    // load the truncated file and fail with no way to recover short of deleting it by hand.
    sweep_stale_staging(&dic_dir);
    let staging = dic_dir.join(staging_name());
    // Exclusive creation, so the directory is ours: never clear a same-named path first,
    // which would be someone else's tree in the unlikely event of a name collision.
    fs::create_dir(&staging)?;
    let result = unpack_into_place(&body, &staging, &dic_dir);
    if let Err(e) = fs::remove_dir_all(&staging) {
        // Not fatal -- the dictionary is already in place -- but a leftover staging
        // directory is worth saying out loud rather than dropping on the floor.
        log::warn!("Failed to remove staging directory {:?}: {}", staging, e);
    }
    result
}

/// How long a staging directory must have gone untouched before it counts as abandoned.
///
/// This is a heuristic, not a guarantee. A directory's mtime moves when entries are added
/// or removed directly inside it, but not while an already-created file deeper in the tree
/// is still being written, so a very slow unpack could in principle look idle. An hour is
/// orders of magnitude beyond how long unpacking this archive takes in practice.
const STAGING_STALE_AFTER: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Remove staging directories left behind by runs that were killed mid-unpack.
///
/// Names are unique per run, so nothing else would ever reuse and clean them up. Failures
/// are logged and ignored: this is housekeeping, not part of installing the dictionary, and
/// one unreadable entry must not stop the rest from being swept.
fn sweep_stale_staging(dic_dir: &Path) {
    sweep_staging_older_than(dic_dir, STAGING_STALE_AFTER)
}

fn sweep_staging_older_than(dic_dir: &Path, stale_after: std::time::Duration) {
    let entries = match fs::read_dir(dic_dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(".staging-") {
            continue;
        }
        // An entry whose age cannot be determined is left alone: skipping housekeeping is
        // always safer than deleting something that may still be in use.
        let abandoned = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > stale_after);
        if abandoned {
            if let Err(e) = fs::remove_dir_all(entry.path()) {
                log::warn!(
                    "Failed to remove stale staging directory {:?}: {}",
                    entry.path(),
                    e
                );
            }
        }
    }
}

/// A staging directory name that concurrent unpacks are practically certain not to share.
///
/// The pid alone is not enough: containers with separate pid namespaces can share a HOME
/// volume and hand out the same pid, and two instances of this crate inside one process
/// share it outright. Adding the clock and a process-local counter covers both. It is not
/// a hard guarantee -- `fs::create_dir` in the caller is what actually claims the name.
fn staging_name() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        ".staging-{}-{}-{}",
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

/// Move `dest` out of the way so a freshly unpacked copy can take its place.
///
/// Returns `true` when `dest` turned out to hold a complete dictionary after all -- a
/// concurrent process finished it between the caller's completeness check and this call --
/// in which case it has been put back and the caller must not install over it.
///
/// Displacing with a `rename` rather than deleting in place matters: a dictionary another
/// process completes in the meantime is carried off whole and can be handed straight back,
/// instead of being destroyed halfway through a recursive delete.
fn displace_existing(
    dest: &Path,
    displaced: &Path,
    leaf: &Path,
    installed: &Path,
) -> Result<bool, DicError> {
    match fs::rename(dest, displaced) {
        Ok(()) => {
            if displaced.join(leaf).is_file() {
                if let Err(e) = fs::rename(displaced, dest) {
                    // A third process can fill `dest` while we hold the good copy aside.
                    // Its dictionary is just as usable, so only fail if nothing landed.
                    if !installed.is_file() {
                        return Err(e.into());
                    }
                }
                return Ok(true);
            }
            Ok(false)
        }
        // Another process cleared it first; nothing to move aside.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => {
            if installed.is_file() {
                Ok(true)
            } else {
                Err(e.into())
            }
        }
    }
}

/// Move the freshly unpacked dictionary from `staging` into `dic_dir`.
///
/// Every step that publishes something is a `rename`, so a reader either sees no dictionary
/// or a complete one. What this does *not* do is coordinate between processes: two of them
/// recovering from the same incomplete directory at the same moment can still leave the
/// destination briefly absent, and a third process checking in that instant would fail to
/// load it. Closing that fully needs an inter-process lock; single-process use -- the
/// normal case -- is unaffected.
fn unpack_into_place(body: &[u8], staging: &Path, dic_dir: &Path) -> Result<(), DicError> {
    let decoder = xz2::read::XzDecoder::new(body);
    tar::Archive::new(decoder).unpack(staging)?;

    let top = Path::new(MECAB_DIC)
        .components()
        .next()
        .ok_or_else(|| -> DicError { "MECAB_DIC has no top-level directory".into() })?
        .as_os_str()
        .to_owned();
    let leaf = Path::new(MECAB_DIC)
        .strip_prefix(&top)
        .map_err(|_| -> DicError { "MECAB_DIC is a bare directory name".into() })?;
    if !staging.join(MECAB_DIC).is_file() {
        return Err(format!("archive does not contain {}", MECAB_DIC).into());
    }

    let dest = dic_dir.join(&top);
    let installed = dic_dir.join(MECAB_DIC);
    // Completeness is judged by the file get_tokenizer() actually opens, and by it being a
    // file. An interrupted run -- or the older implementation, which unpacked straight to
    // the destination -- can leave the directory behind without the dictionary inside, and
    // treating that as "already installed" would discard the good copy we just fetched and
    // then fail on the missing file.
    if installed.is_file() {
        return Ok(());
    }

    if dest.exists() && displace_existing(&dest, &staging.join("displaced"), leaf, &installed)? {
        return Ok(());
    }

    if let Err(e) = fs::rename(staging.join(&top), &dest) {
        // A concurrent process can win between the checks above and this rename. Its copy is
        // just as good as ours, so only report the error if nothing usable ended up there.
        if !installed.is_file() {
            return Err(e.into());
        }
    }
    Ok(())
}

fn download_dic() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to build the Tokio runtime for the MeCab dictionary download");
    rt.block_on(async {
        if let Err(e) = fetch_and_unpack_dic().await {
            // Logged as well as panicked: callers that capture `log` output but not stderr
            // would otherwise see nothing but the unwound panic.
            log::error!(
                "Failed to download MeCab dictionary from {}: {}",
                DIC_URL,
                e
            );
            panic!(
                "Failed to download MeCab dictionary from {}: {}",
                DIC_URL, e
            );
        }
    })
}

/// Whether the dictionary at `path` still has to be fetched.
fn needs_download(path: &Path) -> bool {
    !path.is_file()
}

fn get_tokenizer() -> Tokenizer {
    // create tokenizer
    let mecab_dic_path = format!(
        "{}/.mecab/dic/{}",
        std::env::var("HOME").unwrap(),
        MECAB_DIC
    );
    // `is_file()`, not `exists()`: an interrupted run can leave a directory or a stray entry
    // at this path, and treating that as installed would skip the download and then fail
    // when the file is opened below.
    if needs_download(Path::new(&mecab_dic_path)) {
        // Download on a dedicated thread that owns its own runtime. Spawning onto an
        // ambient runtime and then blocking this thread deadlocks under a current-thread
        // runtime: the spawned task is never polled while the thread sleeps, so the
        // download silently never happens.
        let downloader = std::thread::spawn(download_dic);

        // Wait for the thread itself, with no deadline of our own. DOWNLOAD_TIMEOUT bounds
        // the HTTP request -- unpacking and renaming afterwards rely on the filesystem
        // making progress -- so this is a practical bound, not a hard guarantee. A deadline
        // here would be worse: it would detach a thread that keeps downloading into a Lazy
        // our own panic has already poisoned, and would race with a download that finished
        // during the final sleep.
        let pb = ProgressBar::new_spinner();
        pb.set_style(
            indicatif::ProgressStyle::default_spinner()
                .template("{spinner:.green} [{elapsed_precise}] {msg}")
                .unwrap(),
        );
        pb.set_message("downloading MeCab dictionary");
        while !downloader.is_finished() {
            std::thread::sleep(std::time::Duration::from_millis(100));
            pb.tick();
        }
        pb.finish_and_clear();

        // Re-raise the downloader's panic so the caller sees the HTTP status or IO error,
        // rather than a confusing failure when the missing file is opened below.
        if let Err(payload) = downloader.join() {
            std::panic::resume_unwind(payload);
        }
    }

    let reader = zstd::Decoder::new(fs::File::open(mecab_dic_path).unwrap()).unwrap();
    let mut dic = Dictionary::read(reader).unwrap();
    let mut f = csv::Reader::from_reader(Cursor::new(MECAB_USER_DIC));
    let lines = f
        .records()
        .map(|r| r.unwrap())
        .collect::<Vec<csv::StringRecord>>();
    if lines.len() > 0 {
        dic = dic
            .reset_user_lexicon_from_reader(Some(BufReader::new(Cursor::new(MECAB_USER_DIC))))
            .unwrap();
    }
    return Tokenizer::new(dic)
        .ignore_space(true)
        .unwrap()
        .max_grouping_len(24);
}

/// Tokenise Japanese text with MeCab.
///
/// The first call initialises the tokeniser, downloading the dictionary to
/// `~/.mecab/dic/` if it is not already cached. Later calls reuse it, serialised behind a
/// mutex.
///
/// # Panics
///
/// If the dictionary cannot be downloaded or read.
pub fn mecab_tokenize(text: &str) -> Vec<MeCabToken> {
    let mut tokens: Vec<MeCabToken> = Vec::new();
    MECAB_WORKER.lock().unwrap().reset_sentence(text);
    MECAB_WORKER.lock().unwrap().tokenize();

    for t in MECAB_WORKER.lock().unwrap().token_iter() {
        let features = t.feature().split(',').collect::<Vec<&str>>();
        tokens.push(MeCabToken {
            surface: t.surface().to_string(),
            pos1: features.get(0).unwrap_or(&"").to_string(),
            pos2: features.get(1).unwrap_or(&"").to_string(),
            feature: features.get(2).unwrap_or(&"").to_string(),
        });
    }
    return tokens;
}

/// Append a word to the MeCab user dictionary CSV.
///
/// Writes to the relative path `src/mecab/dic/user_dic.csv`, so it only has an effect when
/// the process runs from a checkout laid out that way. The dictionary is embedded at
/// compile time, so an addition takes effect on the next build.
pub fn add_word_to_user_dic(word: &str) {
    let mut f = csv::Reader::from_reader(std::io::Cursor::new(MECAB_USER_DIC));
    let lines = f
        .records()
        .map(|r| r.unwrap())
        .collect::<Vec<csv::StringRecord>>();
    let tokens = lines
        .iter()
        .map(|r| r.get(0).unwrap())
        .collect::<Vec<&str>>();

    if tokens.contains(&word) {
        return;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("src/mecab/dic/user_dic.csv")
        .unwrap();
    file.write_all(format!("{},1000,1000,0,カスタム名詞,{}\n", word, word).as_bytes())
        .unwrap();
}
