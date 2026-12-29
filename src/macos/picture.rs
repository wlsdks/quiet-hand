//! A picture of the app's own window, for what no part tells: a drawn map, a
//! box in a text. macOS needs the permission to record the screen for it.

use std::{
    fs,
    path::Path,
    process::Command,
    sync::{
        Mutex, TryLockError,
        mpsc::{RecvTimeoutError, channel},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use objc2::{
    AnyThread,
    rc::{Retained, autoreleasepool},
};
use objc2_core_graphics::CGPreflightScreenCaptureAccess;
use objc2_foundation::{NSArray, NSData, NSDictionary};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

use super::peek;
use crate::Refusal;

/// Those who ask over MCP often wait no longer than a minute.
const READ_WITHIN: Duration = Duration::from_secs(40);

const GETS_READY_WITHIN: Duration = Duration::from_secs(300);

/// The window a picture shows, with its size in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pictured {
    pub window: i32,
    pub width: f64,
    pub height: f64,
}

/// The window that a picture would show now, and that `Act::PressAt` would press.
pub fn pictured(pid: i32) -> Option<Pictured> {
    foremost_window(pid).map(|w| Pictured {
        window: w.number,
        width: w.frame.w,
        height: w.frame.h,
    })
}

/// Writes the app's foremost window to a PNG file, also while other windows
/// cover it. Nothing else on the screen gets into it. Hands over which
/// one it is and its size in points, which `Act::PressAt` counts in.
pub fn picture(pid: i32, file: &Path) -> Result<Pictured, Refusal> {
    let window = pictured(pid).ok_or(Refusal::NoSuchPart)?;
    take(window, file)
}

fn take(window: Pictured, file: &Path) -> Result<Pictured, Refusal> {
    let done = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-o", "-l", &window.window.to_string()])
        .arg(file)
        .status();
    match done {
        Ok(status) if status.success() && file.exists() => Ok(window),
        _ => Err(Refusal::NotAllowed),
    }
}

/// A line of text in a picture, and its place in points from the upper left corner.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Written {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// From 0 to 1, how sure the system is.
    pub sure: f32,
}

/// Reads the text in a picture of a window, on this Mac alone. For what is drawn and no part.
///
/// It takes a moment, but macOS gets ready for each program that is new to it, which took from
/// 20 seconds to two minutes. That goes on by itself after `ReaderNotReady`.
pub fn written_in(file: &Path, of: &Pictured) -> Result<Vec<Written>, Refusal> {
    // Read here, for whoever asks may delete the file as soon as there is an answer.
    let (bytes, of) = (fs::read(file).map_err(cannot_read)?, *of);
    read_in_time(bytes, of, READ_WITHIN)
}

/// Reads the text in one window, if macOS does it that soon. The picture is gone afterwards.
pub(super) fn read_window(
    window: &peek::Window,
    within: Duration,
) -> Result<Vec<Written>, Refusal> {
    let of = Pictured {
        window: window.number,
        width: window.frame.w,
        height: window.frame.h,
    };
    let name = format!(
        "quiet-hand-list-{}-{}.png",
        std::process::id(),
        window.number
    );
    let file = std::env::temp_dir().join(name);
    let bytes = take(of, &file).and_then(|_| fs::read(&file).map_err(cannot_read));
    let _ = fs::remove_file(&file);
    read_in_time(bytes?, of, within)
}

/// Has macOS get ready to read pictures, which the first reading would wait for. It takes a
/// moment if that was done before.
pub fn get_reader_ready() -> Result<(), Refusal> {
    let of = Pictured {
        window: 0,
        width: 1.0,
        height: 1.0,
    };
    read_in_time(include_bytes!("words.png").to_vec(), of, GETS_READY_WITHIN).map(|_| ())
}

/// Whether macOS lets this program take pictures of other apps.
pub fn may_see_the_screen() -> bool {
    CGPreflightScreenCaptureAccess()
}

fn read_in_time(bytes: Vec<u8>, of: Pictured, within: Duration) -> Result<Vec<Written>, Refusal> {
    static READER: Mutex<()> = Mutex::new(());
    in_time(&READER, within, move || {
        // Two programs that begin with it at once make it fail in both.
        let turn = std::env::temp_dir().join("quiet-hand-reader.lock");
        let turn = fs::File::create(turn).map_err(cannot_read)?;
        turn.lock().map_err(cannot_read)?;
        autoreleasepool(|_| read(&bytes, &of))
    })?
}

/// Does it on a thread of its own, which goes on if it takes too long. One at a time: the
/// next would only wait for the same thing.
fn in_time<T: Send + 'static>(
    one: &'static Mutex<()>,
    within: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Refusal> {
    let until = Instant::now() + within;
    while matches!(one.try_lock(), Err(TryLockError::WouldBlock)) {
        if Instant::now() > until {
            return Err(Refusal::ReaderNotReady);
        }
        sleep(Duration::from_millis(20));
    }
    let (tell, told) = channel();
    std::thread::spawn(move || {
        let _alone = one.lock();
        let _ = tell.send(work());
    });
    let left = until.saturating_duration_since(Instant::now());
    told.recv_timeout(left).map_err(|e| match e {
        RecvTimeoutError::Timeout => Refusal::ReaderNotReady,
        RecvTimeoutError::Disconnected => cannot_read("it ended early"),
    })
}

fn cannot_read(why: impl std::fmt::Display) -> Refusal {
    let why = why.to_string();
    Refusal::CannotRead { why }
}

fn read(picture: &[u8], of: &Pictured) -> Result<Vec<Written>, Refusal> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setAutomaticallyDetectsLanguage(true);
    // It would make words out of names and numbers.
    request.setUsesLanguageCorrection(false);
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &NSData::with_bytes(picture),
        &NSDictionary::new(),
    );
    let asked: Retained<VNRequest> = Retained::into_super(Retained::into_super(request.clone()));
    handler
        .performRequests_error(&NSArray::from_retained_slice(&[asked]))
        .map_err(|error| cannot_read(error.localizedDescription()))?;
    // No text at all is told as none.
    let lines = request.results().map_or_else(Vec::new, |l| l.to_vec());
    let lines = lines.into_iter().filter_map(|line| {
        let best = line.topCandidates(1).firstObject()?;
        // It counts from the lower left corner, and the whole is 1 by 1.
        let frame = unsafe { line.boundingBox() };
        Some(Written {
            text: best.string().to_string(),
            x: frame.origin.x * of.width,
            y: (1.0 - frame.origin.y - frame.size.height) * of.height,
            w: frame.size.width * of.width,
            h: frame.size.height * of.height,
            sure: best.confidence(),
        })
    });
    Ok(lines.collect())
}

pub(super) fn foremost_window(pid: i32) -> Option<peek::Window> {
    let mut ours = peek::windows();
    ours.retain(|w| w.owner == pid);
    let at = ours.iter().position(|w| w.seen).unwrap_or(0);
    (at < ours.len()).then(|| ours.swap_remove(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_that_is_not_ready_keeps_nobody_waiting() {
        static ONE: Mutex<()> = Mutex::new(());
        let (soon, late) = (Duration::from_millis(100), Duration::from_millis(600));
        let slow = move || sleep(late);
        assert_eq!(in_time(&ONE, soon, slow), Err(Refusal::ReaderNotReady));
        // The first is still at it, so a second is not begun beside it.
        assert_eq!(in_time(&ONE, soon, || ()), Err(Refusal::ReaderNotReady));
        assert_eq!(in_time(&ONE, late * 5, || 7), Ok(7));
    }
}
