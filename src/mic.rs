use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::Media::Audio::*;

const HEADER: u32 = size_of::<WAVEHDR>() as u32;
const COUNT: usize = 32;
struct Buffer {
    header: WAVEHDR,
    samples: [i16; 640],
}
pub struct Mic {
    handle: HWAVEIN,
    buffers: Box<[Buffer]>,
    next: usize,
    prepared: usize,
}

fn check(code: u32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("Microphone error {code}. Check Windows microphone access and the default recording device."))
    }
}
impl Mic {
    pub fn start() -> Result<Self, String> {
        unsafe {
            let format = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 1,
                nSamplesPerSec: 16000,
                nAvgBytesPerSec: 32000,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut handle = null_mut();
            check(waveInOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, 0))?;
            let mut mic = Self {
                handle,
                buffers: (0..COUNT).map(|_| zeroed()).collect(),
                next: 0,
                prepared: 0,
            };
            for buffer in &mut mic.buffers {
                buffer.header.lpData = buffer.samples.as_mut_ptr().cast();
                buffer.header.dwBufferLength = 1280;
                check(waveInPrepareHeader(handle, &mut buffer.header, HEADER))?;
                mic.prepared += 1;
                check(waveInAddBuffer(handle, &mut buffer.header, HEADER))?;
            }
            check(waveInStart(handle))?;
            Ok(mic)
        }
    }
    pub fn read(&mut self, stop: bool) -> Result<Vec<f32>, String> {
        unsafe {
            if stop {
                check(waveInReset(self.handle))?
            }
            let mut audio = Vec::new();
            for _ in 0..COUNT {
                let buffer = &mut self.buffers[self.next];
                let flags = std::ptr::addr_of!(buffer.header.dwFlags).read_unaligned();
                if flags & WHDR_DONE == 0 {
                    break;
                }
                let count = buffer.header.dwBytesRecorded as usize / 2;
                audio.extend(buffer.samples[..count].iter().map(|&x| x as f32 / 32768.));
                if !stop {
                    check(waveInAddBuffer(self.handle, &mut buffer.header, HEADER))?
                }
                self.next = (self.next + 1) % COUNT;
            }
            Ok(audio)
        }
    }
}
impl Drop for Mic {
    fn drop(&mut self) {
        unsafe {
            waveInReset(self.handle);
            for buffer in &mut self.buffers[..self.prepared] {
                waveInUnprepareHeader(self.handle, &mut buffer.header, HEADER);
            }
            waveInClose(self.handle);
        }
    }
}
