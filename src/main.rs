#![windows_subsystem = "windows"]
mod mic;
mod roman;
mod tray;
use std::{fs, time::Instant};
use tinyasr::{Event, Models, Options, Session, Word};
use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};

fn load(lang: &str) -> Result<Models, String> {
    let path = if lang == "en" {
        "models/en-ru-uk.tzf"
    } else {
        "models/hi-mr-ur.tzf"
    };
    let mut models = Models::load_file(path, "models/silero_vad.onnx")?;
    models.set_threads(2);
    Ok(models)
}
struct Speech<'a> {
    session: Session<'a>,
    committed: String,
    preview: String,
    roman: bool,
}
fn append(text: &mut String, words: Vec<Word>) {
    for w in words {
        if !text.is_empty() && !w.join {
            text.push(' ')
        }
        text.push_str(&w.text);
    }
}
impl<'a> Speech<'a> {
    fn new(models: &'a Models, lang: &str) -> Result<Self, String> {
        let start = Instant::now();
        let options = Options {
            low_cpu: true,
            clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
            ..Options::default()
        };
        Ok(Self {
            session: Session::new(models, lang, options)?,
            committed: String::new(),
            preview: String::new(),
            roman: lang == "hi",
        })
    }
    fn feed(&mut self, audio: &[f32], finish: bool) -> String {
        let mut events = self.session.push(audio);
        if finish {
            events.extend(self.session.finish())
        }
        for event in events {
            match event {
                Event::Commit(words) => {
                    append(&mut self.committed, words);
                    self.preview.clear()
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    append(&mut self.committed, words)
                }
                Event::Partial { open, tail } => {
                    self.preview.clear();
                    append(&mut self.preview, open);
                    append(&mut self.preview, tail)
                }
                _ => (),
            }
        }
        let text = if finish || self.preview.is_empty() {
            self.committed.clone()
        } else {
            format!("{} {}", self.committed, self.preview)
                .trim()
                .to_owned()
        };
        if self.roman {
            roman::convert(&text)
        } else {
            text
        }
    }
}
fn benchmark(lang: &str) -> Result<(), String> {
    let input = fs::read(format!(".test/{lang}.pcm")).map_err(|e| e.to_string())?;
    let audio: Vec<_> = input
        .chunks_exact(2)
        .map(|v| i16::from_le_bytes([v[0], v[1]]) as f32 / 32768.)
        .collect();
    let start = Instant::now();
    let models = load(lang)?;
    let mut speech = Speech::new(&models, lang)?;
    let init = start.elapsed().as_millis();
    let start = Instant::now();
    for chunk in audio.chunks(640) {
        speech.feed(chunk, false);
    }
    let release = Instant::now();
    let result = speech.feed(&[], true);
    let finish = release.elapsed().as_millis();
    let elapsed = start.elapsed().as_millis();
    let mut mem: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of_val(&mem) as u32;
    unsafe {
        GetProcessMemoryInfo(GetCurrentProcess(), &mut mem, size);
    }
    fs::write(format!(".test/{lang}.txt"),format!("{lang} audio {} ms load {init} ms decode {elapsed} ms final {finish} ms peak {:.1} MB raw {} => {result}",audio.len()/16,mem.PeakWorkingSetSize as f64/1e6,speech.committed)).map_err(|e|e.to_string())
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--bench") {
        if let Err(e) = benchmark(&args[2]) {
            let _ = fs::write(format!(".test/{}.txt", args[2]), e);
            std::process::exit(1)
        }
        return;
    }
    let exe = std::env::current_exe().unwrap();
    std::env::set_current_dir(exe.parent().unwrap()).unwrap();
    tray::run(args.get(1).map(String::as_str));
}
