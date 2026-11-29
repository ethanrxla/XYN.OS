use std::{path::Path, process::Command};
use xyn_media::{decode_file, open_waveform};

fn ffmpeg(args: &[&str], output: &Path) {
    let result = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error"])
        .args(args)
        .arg(output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "requires FFmpeg and ffprobe"]
fn untagged_variable_bitrate_import_and_cache_preserve_the_tail() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("untagged.mp3");
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "anoisesrc=r=48000:a=0.9:d=1:s=42",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=mono:d=9",
            "-filter_complex",
            "[0:a][1:a]concat=n=2:v=0:a=1",
            "-c:a",
            "libmp3lame",
            "-q:a",
            "0",
            "-write_xing",
            "0",
        ],
        &path,
    );
    let result = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_packets",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=nb_read_packets",
            "-of",
            "csv=p=0",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    let frames = String::from_utf8(result.stdout)
        .unwrap()
        .trim()
        .parse::<u64>()
        .unwrap()
        * 1152;
    let audio = decode_file(&path, |_, _| Ok(())).unwrap();
    let waveform = open_waveform(&path, dir.path().join("cache")).unwrap();
    assert_eq!((audio.frames, waveform.info().frames), (frames, frames));
}
