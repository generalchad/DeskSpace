//! Scripting verbs between processes (ROADMAP D46): `signal_verb` sends a
//! `Verb` to the running instance as `WM_COPYDATA`, and the controller hands
//! the message to `on_copy_data`, which raises `Event::Verb`.
//!
//! The payload is the verb's `Verb::to_args` as UTF-8, separated by NUL,
//! which no command-line argument can hold. `WM_COPYDATA` carries it across
//! processes, and UIPI already refuses one from a process of lower integrity.
//! https://learn.microsoft.com/en-us/windows/win32/dataxchg/wm-copydata

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowThreadProcessId, HWND_MESSAGE, IsWindow, ReplyMessage,
    SMTO_ABORTIFHUNG, SendMessageTimeoutW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPYDATA,
};
use windows::core::w;

use crate::input::{Event, Verb, VerbError};
use crate::win32::{desktop_entry, runtime};

/// `COPYDATASTRUCT::dwData` for a verb, the ASCII of "DSVB". It crosses
/// processes, so it never changes.
const VERB_TAG: usize = 0x4453_5642;

/// The largest payload either side accepts.
const MAX_VERB_BYTES: usize = 4 * 1024;

/// How long a sender waits for the running instance to answer. It answers
/// as soon as it has read the verb, before acting on it.
const ANSWER_TIMEOUT_MS: u32 = 5_000;

/// What became of a verb sent to the running instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerbDelivery {
    /// The instance took the verb, and acts on it once it is free.
    Taken,
    /// No instance runs for the settings file.
    NoInstance,
    /// The instance refused the verb: one it does not know (an older
    /// build), or a sender it does not trust. A verb too long to send is
    /// refused before it is sent.
    Refused,
    /// The instance did not answer in time, or Windows would not deliver
    /// the message (to an elevated instance from a sender that is not).
    NoAnswer,
}

/// Why a payload is not a verb.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum PayloadError {
    #[error("the verb is empty")]
    Empty,
    #[error("the verb is {0} bytes, over the limit of {MAX_VERB_BYTES}")]
    TooLarge(usize),
    #[error("the verb is not UTF-8")]
    NotUtf8,
    #[error(transparent)]
    Verb(#[from] VerbError),
}

fn encode(verb: &Verb) -> Vec<u8> {
    verb.to_args().join("\0").into_bytes()
}

/// Reads a verb from a payload another process sent, checking its size and
/// encoding before `Verb::parse` reads it.
fn decode_verb(payload: &[u8]) -> Result<Verb, PayloadError> {
    if payload.is_empty() {
        return Err(PayloadError::Empty);
    }
    if payload.len() > MAX_VERB_BYTES {
        return Err(PayloadError::TooLarge(payload.len()));
    }
    let text = std::str::from_utf8(payload).map_err(|_| PayloadError::NotUtf8)?;
    let args: Vec<String> = text.split('\0').map(str::to_owned).collect();
    Ok(Verb::parse(&args)?)
}

/// Sends `verb` to the running instance for `key` (`instance_key`) and
/// waits, bounded, for its answer.
pub fn signal_verb(key: &str, verb: &Verb) -> VerbDelivery {
    let payload = encode(verb);
    if payload.len() > MAX_VERB_BYTES {
        tracing::warn!(bytes = payload.len(), "the verb is too long to send");
        return VerbDelivery::Refused;
    }
    match desktop_entry::find_controller(key) {
        Some(controller) => send_payload(controller, &payload),
        None => VerbDelivery::NoInstance,
    }
}

fn send_payload(controller: HWND, payload: &[u8]) -> VerbDelivery {
    // The receiver refuses a message that names no live sender window.
    let Some(sender) = SenderWindow::create() else {
        return VerbDelivery::NoAnswer;
    };
    let data = COPYDATASTRUCT {
        dwData: VERB_TAG,
        cbData: payload.len() as u32,
        lpData: payload.as_ptr().cast_mut().cast(),
    };
    let mut answer = 0;
    // SAFETY: `data` and the `payload` it points into outlive this
    // synchronous call; Windows copies them into the receiver's process.
    let sent = unsafe {
        SendMessageTimeoutW(
            controller,
            WM_COPYDATA,
            WPARAM(sender.0.0 as usize),
            LPARAM(std::ptr::from_ref(&data) as isize),
            SMTO_ABORTIFHUNG,
            ANSWER_TIMEOUT_MS,
            Some(&mut answer),
        )
    };
    drop(sender);
    match (sent.0 != 0, answer != 0) {
        (false, _) => VerbDelivery::NoAnswer,
        (true, false) => VerbDelivery::Refused,
        (true, true) => VerbDelivery::Taken,
    }
}

/// A message-only window that names this process as a verb's sender, for
/// as long as the send lasts.
struct SenderWindow(HWND);

impl SenderWindow {
    fn create() -> Option<Self> {
        // SAFETY: a message-only window of the system "Static" class, made on
        // this thread and destroyed by `Drop` on it.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        };
        match window {
            Ok(window) => Some(Self(window)),
            Err(error) => {
                tracing::warn!(%error, "could not make a window to send the verb from");
                None
            }
        }
    }
}

impl Drop for SenderWindow {
    fn drop(&mut self) {
        // SAFETY: the window was created on this thread by `create`.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// The controller's answer to `WM_COPYDATA`: TRUE once it has taken a verb,
/// FALSE for anything else, which leaves the sender to say so.
///
/// # Safety
/// `wparam` and `lparam` are a `WM_COPYDATA` message's, during its handling.
pub(crate) unsafe fn on_copy_data(wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: the caller's contract.
    let Some(payload) = (unsafe { verb_payload(lparam) }) else {
        return LRESULT(0);
    };
    if !is_trusted_sender(HWND(wparam.0 as *mut _)) {
        tracing::warn!("refused a verb from a window that is gone or in another session");
        return LRESULT(0);
    }
    let verb = match decode_verb(payload) {
        Ok(verb) => verb,
        Err(error) => {
            tracing::warn!(%error, "refused a verb");
            return LRESULT(0);
        }
    };
    // Answer first: acting on the verb can open a window or ask a question,
    // and the sender would wait for that and give up. The payload is not
    // read again once the sender has its answer.
    // SAFETY: plain call; it does nothing for a message this thread sent.
    let _ = unsafe { ReplyMessage(LRESULT(1)) };
    runtime::dispatch(Event::Verb(verb));
    LRESULT(1)
}

/// The bytes of a `WM_COPYDATA` that carries a verb, or `None` for one that
/// does not.
///
/// # Safety
/// `lparam` is a `WM_COPYDATA` message's, and the slice is read only while
/// the message is handled.
unsafe fn verb_payload<'a>(lparam: LPARAM) -> Option<&'a [u8]> {
    // SAFETY: for WM_COPYDATA, lParam points to a COPYDATASTRUCT that Windows
    // keeps valid while the message is handled.
    let data = unsafe { (lparam.0 as *const COPYDATASTRUCT).as_ref() }?;
    if data.dwData != VERB_TAG {
        return None;
    }
    if data.lpData.is_null() || data.cbData == 0 {
        return Some(&[]);
    }
    // SAFETY: Windows copied `cbData` bytes to `lpData` in this process.
    Some(unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) })
}

/// Whether `sender`, the window a `WM_COPYDATA` names, is a live window of a
/// process in this one's session.
fn is_trusted_sender(sender: HWND) -> bool {
    let mut process = 0;
    // SAFETY: plain queries; a stale handle only fails them.
    unsafe {
        if !IsWindow(Some(sender)).as_bool()
            || GetWindowThreadProcessId(sender, Some(&mut process)) == 0
        {
            return false;
        }
        let ours = session_of(GetCurrentProcessId());
        ours.is_some() && session_of(process) == ours
    }
}

fn session_of(process: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: `session` is a valid out-pointer.
    unsafe { ProcessIdToSessionId(process, &mut session) }
        .ok()
        .map(|()| session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verb_survives_the_trip() {
        let file = std::path::PathBuf::from(r"C:\Users\me\My Settings\a.deskspace-settings.toml");
        for verb in [Verb::Show, Verb::NewSpace, Verb::ImportSettings(file)] {
            assert_eq!(decode_verb(&encode(&verb)), Ok(verb));
        }
    }

    #[test]
    fn an_empty_payload_is_refused() {
        assert_eq!(decode_verb(b""), Err(PayloadError::Empty));
    }

    #[test]
    fn an_oversized_payload_is_refused_before_it_is_read() {
        let mut payload = b"show\0".to_vec();
        payload.resize(MAX_VERB_BYTES + 1, b'a');
        assert_eq!(
            decode_verb(&payload),
            Err(PayloadError::TooLarge(MAX_VERB_BYTES + 1))
        );
        let mut invalid = vec![0xFF; MAX_VERB_BYTES + 1];
        invalid[0] = b's';
        assert!(matches!(
            decode_verb(&invalid),
            Err(PayloadError::TooLarge(_))
        ));
    }

    #[test]
    fn a_payload_that_is_not_utf8_is_refused() {
        assert_eq!(decode_verb(b"sh\xFFow"), Err(PayloadError::NotUtf8));
    }

    #[test]
    fn an_unknown_verb_is_refused() {
        assert!(matches!(
            decode_verb(b"format-disk"),
            Err(PayloadError::Verb(VerbError::Unknown(_)))
        ));
    }

    #[test]
    fn arguments_are_split_on_nul() {
        assert!(matches!(
            decode_verb(b"show\0extra"),
            Err(PayloadError::Verb(VerbError::Arguments(_)))
        ));
        assert!(matches!(
            decode_verb(b"show\0"),
            Err(PayloadError::Verb(VerbError::Arguments(_)))
        ));
    }

    #[test]
    fn this_process_trusts_its_own_window() {
        let sender = SenderWindow::create().expect("a message-only window");
        assert!(is_trusted_sender(sender.0));
        let gone = sender.0;
        drop(sender);
        assert!(!is_trusted_sender(gone));
    }

    #[test]
    fn nothing_answers_for_a_key_no_instance_holds() {
        assert_eq!(
            signal_verb("DeskSpace-test-no-such-instance", &Verb::Show),
            VerbDelivery::NoInstance
        );
    }

    mod round_trip {
        use std::sync::mpsc;
        use std::thread::JoinHandle;

        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{
            DefWindowProcW, DispatchMessageW, GetMessageW, MSG, PostThreadMessageW, WM_QUIT,
        };
        use windows::core::PCWSTR;

        use super::*;
        use crate::win32::window_class::{self, WindowClass};

        const RECEIVER_CLASS: PCWSTR = w!("DeskSpaceVerbSignalTest");

        /// Answers `WM_COPYDATA` as the controller does.
        unsafe extern "system" fn receiver_proc(
            window: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            // SAFETY: forwards Windows' own arguments for the message.
            unsafe {
                if message == WM_COPYDATA {
                    return on_copy_data(wparam, lparam);
                }
                DefWindowProcW(window, message, wparam, lparam)
            }
        }

        /// A message-only window on a thread of its own that pumps messages,
        /// as the controller does, until dropped. That thread has no
        /// runtime, so the verb it takes goes no further.
        struct Receiver {
            window: isize,
            thread_id: u32,
            thread: Option<JoinHandle<()>>,
        }

        impl Receiver {
            fn start() -> Self {
                let (sender, started) = mpsc::channel();
                let thread = std::thread::spawn(move || {
                    window_class::register(WindowClass::new(RECEIVER_CLASS, Some(receiver_proc)))
                        .expect("register the receiver class");
                    // SAFETY: the class was registered above; the window is a
                    // message-only window owned by this thread, destroyed below.
                    unsafe {
                        let window = CreateWindowExW(
                            WINDOW_EX_STYLE(0),
                            RECEIVER_CLASS,
                            w!(""),
                            WINDOW_STYLE(0),
                            0,
                            0,
                            0,
                            0,
                            Some(HWND_MESSAGE),
                            None,
                            Some(window_class::instance().expect("module handle")),
                            None,
                        )
                        .expect("create the receiver window");
                        sender
                            .send((window.0 as isize, GetCurrentThreadId()))
                            .unwrap();
                        let mut message = MSG::default();
                        while GetMessageW(&mut message, None, 0, 0).as_bool() {
                            DispatchMessageW(&message);
                        }
                        let _ = DestroyWindow(window);
                    }
                });
                let (window, thread_id) = started.recv().expect("the receiver started");
                Self {
                    window,
                    thread_id,
                    thread: Some(thread),
                }
            }

            fn send(&self, payload: &[u8]) -> VerbDelivery {
                send_payload(HWND(self.window as *mut _), payload)
            }
        }

        impl Drop for Receiver {
            fn drop(&mut self) {
                // SAFETY: posts to the receiver's own thread, which is pumping.
                let _ =
                    unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
                if let Some(thread) = self.thread.take() {
                    thread.join().expect("the receiver thread ended");
                }
            }
        }

        #[test]
        fn a_running_instance_takes_a_verb() {
            let receiver = Receiver::start();
            for verb in [Verb::Show, Verb::NewSpace] {
                assert_eq!(receiver.send(&encode(&verb)), VerbDelivery::Taken);
            }
        }

        #[test]
        fn a_running_instance_refuses_what_is_not_a_verb() {
            let receiver = Receiver::start();
            assert_eq!(receiver.send(b"format-disk"), VerbDelivery::Refused);
            assert_eq!(receiver.send(b"sh\xFFow"), VerbDelivery::Refused);
            assert_eq!(receiver.send(b""), VerbDelivery::Refused);
            let oversized = vec![b'a'; MAX_VERB_BYTES + 1];
            assert_eq!(receiver.send(&oversized), VerbDelivery::Refused);
        }
    }
}
