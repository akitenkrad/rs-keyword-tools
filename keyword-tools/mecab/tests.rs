use super::*;
use std::time;

#[test]
fn test_dic_dir_is_below_the_home_directory() {
    let home = std::env::home_dir().expect("the test environment must have a home directory");

    assert_eq!(dic_dir().unwrap(), home.join(".mecab").join("dic"));
}

#[test]
fn test_sample() {
    let path = std::path::Path::new(".");
    println!("{:?}", path.display());
    // let mut f = csv::Reader::from_reader(std::io::Cursor::new(MECAB_USER_DIC));
    // let lines = f
    //     .records()
    //     .map(|r| r.unwrap())
    //     .collect::<Vec<csv::StringRecord>>();
    // println!("{:?}", lines[0].get(0));
}
#[test]
fn test_mecab_tokenize() {
    let tokens = mecab_tokenize("すもももももももものうち");
    assert!(!tokens.is_empty());

    let st = time::Instant::now();
    let tokens = mecab_tokenize("今日は晴れです。");
    assert!(!tokens.is_empty());
    println!("Elapsed: {:?}", st.elapsed());
}

#[test]
fn test_mecab_token_ranges_slice_the_original_text() {
    let text = "AWS のサービス";
    let tokens = mecab_tokenize_with_ranges(text);

    assert!(!tokens.is_empty());
    for (surface, range) in tokens {
        assert_eq!(&text[range], surface);
    }
}

#[test]
fn test_mecab_tokenize_uses_the_first_user_dictionary_row() {
    let tokens = mecab_tokenize("AI");

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].surface, "AI");
    assert_eq!(tokens[0].pos1.trim_matches('"'), "Custom Noun");
}

#[test]
fn test_mecab_tokenize_isolated_across_concurrent_calls() {
    const THREADS: usize = 8;
    const ITERATIONS: usize = 50;
    const TEXTS: [&str; THREADS] = [
        "吾輩は猫である。",
        "今日は青空が広がっています。",
        "機械学習で文章を分類します。",
        "東京駅から京都駅まで移動します。",
        "赤い林檎と黄色い香蕉を買いました。",
        "安全な並行処理を確認します。",
        "海辺で白い鳥が飛んでいます。",
        "山道をゆっくり歩きました。",
    ];

    let expected = TEXTS.map(|text| {
        mecab_tokenize(text)
            .into_iter()
            .map(|token| token.surface)
            .collect::<String>()
    });
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(THREADS));
    let handles = TEXTS
        .into_iter()
        .zip(expected)
        .map(|(text, expected)| {
            let barrier = std::sync::Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                for _ in 0..ITERATIONS {
                    let actual = mecab_tokenize(text)
                        .into_iter()
                        .map(|token| token.surface)
                        .collect::<String>();
                    assert_eq!(actual, expected, "tokenisation leaked state for {text}");
                }
            })
        })
        .collect::<Vec<_>>();

    for handle in handles {
        handle.join().unwrap();
    }
}

/// Build an xz-compressed tar holding the given (path, contents) entries.
fn make_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut tarball = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tarball);
        for (path, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            builder.append_data(&mut header, path, *data).unwrap();
        }
        builder.finish().unwrap();
    }
    let mut encoder = liblzma::write::XzEncoder::new(Vec::new(), 1);
    encoder.write_all(&tarball).unwrap();
    encoder.finish().unwrap()
}

/// The two halves of MECAB_DIC: the top-level directory and the path below it.
fn top_and_leaf() -> (std::ffi::OsString, std::path::PathBuf) {
    let path = std::path::Path::new(MECAB_DIC);
    let top = path.components().next().unwrap().as_os_str().to_owned();
    let leaf = path.strip_prefix(&top).unwrap().to_path_buf();
    (top, leaf)
}

/// A scratch `dic_dir` / `staging` pair under the system temp dir, removed on drop.
struct Scratch {
    root: std::path::PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "keyword-tools-test-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("dic")).unwrap();
        std::fs::create_dir_all(root.join("staging")).unwrap();
        Scratch { root }
    }
    fn dic_dir(&self) -> std::path::PathBuf {
        self.root.join("dic")
    }
    fn staging(&self) -> std::path::PathBuf {
        self.root.join("staging")
    }
    fn installed(&self) -> std::path::PathBuf {
        self.dic_dir().join(MECAB_DIC)
    }
    fn file(&self, name: &str) -> std::path::PathBuf {
        self.root.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn test_unpack_into_place_installs_dictionary() {
    let s = Scratch::new("install");
    let archive = make_archive(&[(MECAB_DIC, b"dictionary-bytes")]);

    unpack_into_place(&archive, &s.staging(), &s.dic_dir()).unwrap();

    assert!(s.installed().exists());
    assert_eq!(std::fs::read(s.installed()).unwrap(), b"dictionary-bytes");
}

#[test]
fn test_unpack_into_place_replaces_incomplete_directory() {
    // An interrupted run can leave the top-level directory behind without the dictionary
    // inside it. Judging by the directory alone would discard the good copy and then fail
    // on the missing file.
    let s = Scratch::new("incomplete");
    let top = std::path::Path::new(MECAB_DIC)
        .components()
        .next()
        .unwrap()
        .as_os_str()
        .to_owned();
    std::fs::create_dir_all(s.dic_dir().join(&top)).unwrap();
    std::fs::write(s.dic_dir().join(&top).join("leftover.tmp"), b"junk").unwrap();
    assert!(!s.installed().exists());

    let archive = make_archive(&[(MECAB_DIC, b"dictionary-bytes")]);
    unpack_into_place(&archive, &s.staging(), &s.dic_dir()).unwrap();

    assert!(s.installed().exists());
    assert_eq!(std::fs::read(s.installed()).unwrap(), b"dictionary-bytes");
}

#[test]
fn test_unpack_into_place_keeps_existing_complete_dictionary() {
    // A concurrent process may have installed a complete dictionary first; ours is then
    // redundant and must not clobber it or report failure.
    let s = Scratch::new("existing");
    std::fs::create_dir_all(s.installed().parent().unwrap()).unwrap();
    std::fs::write(s.installed(), b"already-there").unwrap();

    let archive = make_archive(&[(MECAB_DIC, b"dictionary-bytes")]);
    unpack_into_place(&archive, &s.staging(), &s.dic_dir()).unwrap();

    assert_eq!(std::fs::read(s.installed()).unwrap(), b"already-there");
}

#[test]
fn test_unpack_into_place_rejects_corrupt_archive() {
    // What an HTTP error body looks like once it reaches the decoder.
    let s = Scratch::new("corrupt");
    let err = unpack_into_place(b"<html>404 Not Found</html>", &s.staging(), &s.dic_dir())
        .expect_err("a non-xz body must not be accepted as a dictionary");
    println!("corrupt archive rejected: {}", err);
    assert!(!s.installed().exists());
}

#[test]
fn test_unpack_into_place_rejects_archive_without_dictionary() {
    // Structurally valid xz/tar, but missing the file the tokenizer needs.
    let s = Scratch::new("missing-entry");
    let archive = make_archive(&[("some-other-dir/readme.txt", b"nothing useful")]);

    let err = unpack_into_place(&archive, &s.staging(), &s.dic_dir())
        .expect_err("an archive without the dictionary must be rejected");
    println!("archive without dictionary rejected: {}", err);
    assert!(!s.installed().exists());
    // Without the explicit content check this still fails, but as a bare NotFound from the
    // rename -- which reads as a filesystem problem rather than a bad archive. Pin the
    // diagnostic, since that is what the check is for.
    assert!(
        err.to_string().contains("does not contain"),
        "expected an explicit 'archive does not contain' error, got: {}",
        err
    );
}

#[test]
fn test_unpack_into_place_replaces_directory_at_dictionary_path() {
    // `installed` existing is not enough -- a directory sitting where the dictionary file
    // belongs must not be mistaken for a finished install.
    let s = Scratch::new("dir-not-file");
    std::fs::create_dir_all(s.installed()).unwrap();
    assert!(s.installed().exists() && !s.installed().is_file());

    let archive = make_archive(&[(MECAB_DIC, b"dictionary-bytes")]);
    unpack_into_place(&archive, &s.staging(), &s.dic_dir()).unwrap();

    assert!(s.installed().is_file());
    assert_eq!(std::fs::read(s.installed()).unwrap(), b"dictionary-bytes");
}

#[test]
fn test_displace_existing_restores_a_complete_dictionary() {
    // The interleaving the caller cannot reach on its own: another process completes the
    // install between our completeness check and the moment we move the leftover aside.
    // What we displace turns out to be complete, so it must go back untouched and the
    // caller must be told not to install over it.
    let s = Scratch::new("displace-complete");
    let (top, leaf) = top_and_leaf();
    let dest = s.dic_dir().join(&top);
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join(&leaf), b"from-the-other-process").unwrap();

    let restored =
        displace_existing(&dest, &s.staging().join("displaced"), &leaf, &s.installed()).unwrap();

    assert!(restored, "a complete dictionary must be reported as kept");
    assert!(
        !s.staging().join("displaced").exists(),
        "it must be moved back"
    );
    assert_eq!(
        std::fs::read(s.installed()).unwrap(),
        b"from-the-other-process"
    );
}

#[test]
fn test_displace_existing_moves_an_incomplete_directory_aside() {
    let s = Scratch::new("displace-incomplete");
    let (top, leaf) = top_and_leaf();
    let dest = s.dic_dir().join(&top);
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("leftover.tmp"), b"junk").unwrap();
    let displaced = s.staging().join("displaced");

    let restored = displace_existing(&dest, &displaced, &leaf, &s.installed()).unwrap();

    assert!(
        !restored,
        "an incomplete directory must not be reported as kept"
    );
    assert!(!dest.exists(), "the leftover must be out of the way");
    assert!(displaced.join("leftover.tmp").is_file());
}

#[test]
fn test_displace_existing_tolerates_a_destination_cleared_by_someone_else() {
    // `dest` vanishing between the caller's check and the rename is another process
    // getting there first, not an error.
    let s = Scratch::new("displace-vanished");
    let (top, leaf) = top_and_leaf();

    let restored = displace_existing(
        &s.dic_dir().join(&top),
        &s.staging().join("displaced"),
        &leaf,
        &s.installed(),
    )
    .unwrap();

    assert!(!restored);
}

#[test]
fn test_staging_names_are_unique_within_a_process() {
    let names: std::collections::HashSet<String> = (0..1000).map(|_| staging_name()).collect();
    assert_eq!(names.len(), 1000, "staging_name() produced a duplicate");
    assert!(names.iter().all(|n| n.starts_with(".staging-")));
}

#[test]
fn test_needs_download_treats_a_directory_as_missing() {
    // The decision get_tokenizer() makes before spawning the downloader. `exists()` here
    // would see a leftover directory sitting at the dictionary path, skip the download,
    // and then fail when that path is opened as a file.
    let s = Scratch::new("needs-download");
    let path = s.installed();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();

    assert!(
        needs_download(&path),
        "a missing dictionary must be fetched"
    );

    std::fs::create_dir_all(&path).unwrap();
    assert!(
        needs_download(&path),
        "a directory at the dictionary path must be fetched, not trusted"
    );

    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, b"dictionary-bytes").unwrap();
    assert!(
        !needs_download(&path),
        "an installed dictionary must be kept"
    );
}

#[test]
fn test_sweep_removes_stale_staging_and_spares_everything_else() {
    let s = Scratch::new("sweep-removes");
    let stale = s.dic_dir().join(".staging-old");
    let unrelated = s.dic_dir().join("unidic-something");
    // A plain file whose name looks like staging: remove_dir_all fails on it, and it must
    // be left exactly as it was.
    let file_named_like_staging = s.dic_dir().join(".staging-not-a-dir");
    std::fs::create_dir_all(stale.join("nested")).unwrap();
    std::fs::create_dir_all(&unrelated).unwrap();
    std::fs::write(&file_named_like_staging, b"x").unwrap();

    // Zero threshold: everything already on disk counts as abandoned.
    sweep_staging_older_than(&s.dic_dir(), std::time::Duration::ZERO);

    assert!(
        !stale.exists(),
        "an abandoned staging directory must be removed"
    );
    assert!(
        unrelated.exists(),
        "non-staging entries must never be touched"
    );
    assert!(
        file_named_like_staging.is_file(),
        "remove_dir_all cannot delete a plain file; it must be left as it was"
    );
    assert_eq!(std::fs::read(&file_named_like_staging).unwrap(), b"x");
    // What this does NOT prove: read_dir order is unspecified, so a sweep that gave up on
    // its first error would still satisfy these assertions whenever the stale directory
    // happens to be visited first -- verified empirically by injecting an early return,
    // which this test did not catch. That the loop keeps going is established by reading
    // it, not by this test; making it order-independent would mean putting an error
    // injection hook in the production path.
}

#[test]
fn test_sweep_spares_staging_that_is_not_stale_yet() {
    let s = Scratch::new("sweep-spares");
    let fresh = s.dic_dir().join(".staging-fresh");
    std::fs::create_dir_all(&fresh).unwrap();

    sweep_staging_older_than(&s.dic_dir(), std::time::Duration::from_secs(3600));

    assert!(
        fresh.exists(),
        "a run still in flight must keep its directory"
    );
}

#[test]
fn test_add_word_to_user_dic_at_preserves_a_disk_duplicate() {
    let s = Scratch::new("user-dic-duplicate");
    let path = s.file("user_dic.csv");
    let contents = b"\"Disk Only\",1000,1000,0,\"Custom Noun\",\"Disk Only\"\n";
    std::fs::write(&path, contents).unwrap();

    add_word_to_user_dic_at(&path, "Disk Only");

    assert_eq!(std::fs::read(path).unwrap(), contents);
}

#[test]
fn test_add_word_to_user_dic_at_uses_embedded_dictionary_when_file_is_missing() {
    let s = Scratch::new("user-dic-embedded-duplicate");
    let path = s.file("user_dic.csv");

    add_word_to_user_dic_at(&path, "AI");

    assert!(
        !path.exists(),
        "an embedded duplicate must not create a file"
    );
}

#[test]
fn test_add_word_to_user_dic_at_prefers_existing_disk_contents() {
    let s = Scratch::new("user-dic-disk-precedence");
    let path = s.file("user_dic.csv");
    std::fs::write(
        &path,
        b"\"Existing\",1000,1000,0,\"Custom Noun\",\"Existing\"\n",
    )
    .unwrap();

    add_word_to_user_dic_at(&path, "AI");

    let records = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_path(path)
        .unwrap()
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].get(0), Some("AI"));
}

#[test]
fn test_add_word_to_user_dic_at_appends_csv_after_missing_newline() {
    let s = Scratch::new("user-dic-append");
    let path = s.file("user_dic.csv");
    std::fs::write(
        &path,
        b"\"Existing\",1000,1000,0,\"Custom Noun\",\"Existing\"",
    )
    .unwrap();

    add_word_to_user_dic_at(&path, "alpha,beta");

    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        "\"Existing\",1000,1000,0,\"Custom Noun\",\"Existing\"\n\
         \"alpha,beta\",1000,1000,0,\"Custom Noun\",\"alpha,beta\"\n"
    );
}
