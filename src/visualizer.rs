use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows::core::GUID;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

pub const MAX_BANDS: usize = 24;
const FFT_SIZE: usize = 1024;
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: GUID =
    GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const KSDATAFORMAT_SUBTYPE_PCM: GUID =
    GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

struct Shared {
    bands: Mutex<[f32; MAX_BANDS]>,
    active: AtomicBool,
    stop: AtomicBool,
}

pub struct Visualizer {
    shared: Arc<Shared>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Visualizer {
    pub fn start() -> Self {
        let shared = Arc::new(Shared {
            bands: Mutex::new([0.0; MAX_BANDS]),
            active: AtomicBool::new(true),
            stop: AtomicBool::new(false),
        });
        let s = shared.clone();
        let handle = thread::Builder::new()
            .name("ff-visualizer".into())
            .spawn(move || capture_loop(s))
            .ok();
        Self { shared, handle }
    }

    pub fn set_active(&self, active: bool) {
        self.shared.active.store(active, Ordering::Relaxed);
        if !active {
            if let Ok(mut b) = self.shared.bands.lock() {
                *b = [0.0; MAX_BANDS];
            }
        }
    }

    pub fn bands(&self) -> [f32; MAX_BANDS] {
        self.shared.bands.lock().map(|b| *b).unwrap_or([0.0; MAX_BANDS])
    }
}

impl Drop for Visualizer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[derive(Clone, Copy)]
enum SampleFmt {
    Float32,
    Pcm16,
    Unsupported,
}

unsafe fn detect_format(pwfx: *const WAVEFORMATEX) -> (SampleFmt, u32, usize) {
    let wf = &*pwfx;
    let channels = wf.nChannels.max(1) as usize;
    let sample_rate = wf.nSamplesPerSec.max(8000);
    let tag = wf.wFormatTag;
    if tag == WAVE_FORMAT_IEEE_FLOAT && wf.wBitsPerSample == 32 {
        return (SampleFmt::Float32, sample_rate, channels);
    }
    if tag == WAVE_FORMAT_PCM && wf.wBitsPerSample == 16 {
        return (SampleFmt::Pcm16, sample_rate, channels);
    }
    if tag == WAVE_FORMAT_EXTENSIBLE && wf.cbSize >= 22 {
        let ext = &*(pwfx as *const WAVEFORMATEXTENSIBLE);
        let sub = std::ptr::addr_of!(ext.SubFormat).read_unaligned();
        if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && wf.wBitsPerSample == 32 {
            return (SampleFmt::Float32, sample_rate, channels);
        }
        if sub == KSDATAFORMAT_SUBTYPE_PCM && wf.wBitsPerSample == 16 {
            return (SampleFmt::Pcm16, sample_rate, channels);
        }
    }
    (SampleFmt::Unsupported, sample_rate, channels)
}

fn capture_loop(shared: Arc<Shared>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    while !shared.stop.load(Ordering::Relaxed) {
        if !shared.active.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(80));
            continue;
        }
        if let Err(()) = run_session(&shared) {
            thread::sleep(Duration::from_millis(300));
        }
    }

    unsafe {
        CoUninitialize();
    }
}

fn run_session(shared: &Shared) -> Result<(), ()> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| ())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|_| ())?;
        let audio_client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|_| ())?;
        let pwfx = audio_client.GetMixFormat().map_err(|_| ())?;
        let (fmt, sample_rate, channels) = detect_format(pwfx);
        if matches!(fmt, SampleFmt::Unsupported) {
            CoTaskMemFree(Some(pwfx as *const _));
            return Err(());
        }

        // 40 ms shared loopback buffer (units of 100 ns)
        let init_res = audio_client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            400_000,
            0,
            pwfx,
            None,
        );
        CoTaskMemFree(Some(pwfx as *const _));
        init_res.map_err(|_| ())?;

        let capture: IAudioCaptureClient = audio_client.GetService().map_err(|_| ())?;
        audio_client.Start().map_err(|_| ())?;

        let mut ring = [0.0f32; FFT_SIZE];
        let mut ring_pos: usize = 0;
        let window = hann_window();
        let mut re = [0.0f32; FFT_SIZE];
        let mut im = [0.0f32; FFT_SIZE];
        let mut mag = [0.0f32; FFT_SIZE / 2];

        while !shared.stop.load(Ordering::Relaxed) && shared.active.load(Ordering::Relaxed) {
            let mut got_data = false;
            loop {
                let packet_len = match capture.GetNextPacketSize() {
                    Ok(n) => n,
                    Err(_) => {
                        let _ = audio_client.Stop();
                        return Err(());
                    }
                };
                if packet_len == 0 {
                    break;
                }
                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut num_frames: u32 = 0;
                let mut flags: u32 = 0;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                    .is_err()
                {
                    let _ = audio_client.Stop();
                    return Err(());
                }
                let silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0;
                let frames = num_frames as usize;
                if frames > 0 {
                    got_data = true;
                    if silent || data_ptr.is_null() {
                        for _ in 0..frames {
                            ring[ring_pos] = 0.0;
                            ring_pos = (ring_pos + 1) & (FFT_SIZE - 1);
                        }
                    } else {
                        match fmt {
                            SampleFmt::Float32 => {
                                let ptr = data_ptr as *const f32;
                                for f in 0..frames {
                                    let mut sum = 0.0f32;
                                    let base = f * channels;
                                    for c in 0..channels {
                                        sum += *ptr.add(base + c);
                                    }
                                    ring[ring_pos] = sum / channels as f32;
                                    ring_pos = (ring_pos + 1) & (FFT_SIZE - 1);
                                }
                            }
                            SampleFmt::Pcm16 => {
                                let ptr = data_ptr as *const i16;
                                for f in 0..frames {
                                    let mut sum = 0.0f32;
                                    let base = f * channels;
                                    for c in 0..channels {
                                        sum += *ptr.add(base + c) as f32 / 32768.0;
                                    }
                                    ring[ring_pos] = sum / channels as f32;
                                    ring_pos = (ring_pos + 1) & (FFT_SIZE - 1);
                                }
                            }
                            SampleFmt::Unsupported => {}
                        }
                    }
                }
                let _ = capture.ReleaseBuffer(num_frames);
            }

            if got_data {
                for i in 0..FFT_SIZE {
                    let s = ring[(ring_pos + i) & (FFT_SIZE - 1)];
                    re[i] = s * window[i];
                    im[i] = 0.0;
                }
                fft_in_place(&mut re, &mut im);
                let norm = 2.0 / FFT_SIZE as f32;
                for i in 0..(FFT_SIZE / 2) {
                    mag[i] = (re[i] * re[i] + im[i] * im[i]).sqrt() * norm;
                }
                let bands = map_to_bands(&mag, sample_rate);
                if let Ok(mut dst) = shared.bands.lock() {
                    *dst = bands;
                }
            }

            thread::sleep(Duration::from_millis(16));
        }

        let _ = audio_client.Stop();
        Ok(())
    }
}

fn hann_window() -> [f32; FFT_SIZE] {
    let mut w = [0.0f32; FFT_SIZE];
    let denom = (FFT_SIZE - 1) as f32;
    for i in 0..FFT_SIZE {
        w[i] = 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / denom).cos());
    }
    w
}

/// Iterative radix-2 Cooley-Tukey FFT in place.
fn fft_in_place(re: &mut [f32; FFT_SIZE], im: &mut [f32; FFT_SIZE]) {
    let n = FFT_SIZE;
    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    // Butterfly stages
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -std::f32::consts::TAU / len as f32;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let mut start = 0usize;
        while start < n {
            let mut wr = 1.0f32;
            let mut wi = 0.0f32;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let vr = re[v_idx] * wr - im[v_idx] * wi;
                let vi = re[v_idx] * wi + im[v_idx] * wr;
                re[v_idx] = re[u_idx] - vr;
                im[v_idx] = im[u_idx] - vi;
                re[u_idx] += vr;
                im[u_idx] += vi;
                let nwr = wr * wlen_re - wi * wlen_im;
                wi = wr * wlen_im + wi * wlen_re;
                wr = nwr;
            }
            start += len;
        }
        len <<= 1;
    }
}

/// Map FFT magnitudes to MAX_BANDS logarithmic frequency bands (55 Hz .. 14 kHz).
fn map_to_bands(mag: &[f32; FFT_SIZE / 2], sample_rate: u32) -> [f32; MAX_BANDS] {
    let mut out = [0.0f32; MAX_BANDS];
    let min_hz = 55.0f32;
    let max_hz = (sample_rate as f32 * 0.45).min(14_000.0).max(min_hz + 100.0);
    let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
    let max_bin = (FFT_SIZE / 2 - 1) as usize;
    let log_ratio = (max_hz / min_hz).ln();

    for b in 0..MAX_BANDS {
        let f0 = min_hz * (log_ratio * b as f32 / MAX_BANDS as f32).exp();
        let f1 = min_hz * (log_ratio * (b + 1) as f32 / MAX_BANDS as f32).exp();
        let mut i0 = (f0 / bin_hz).floor() as usize;
        let mut i1 = (f1 / bin_hz).ceil() as usize;
        i0 = i0.clamp(1, max_bin);
        i1 = i1.clamp(i0, max_bin);
        let mut peak = 0.0f32;
        let mut sum = 0.0f32;
        let count = (i1 - i0 + 1) as f32;
        for i in i0..=i1 {
            let v = mag[i];
            if v > peak {
                peak = v;
            }
            sum += v;
        }
        // Blend RMS-like average and peak for snappy yet balanced bars
        let raw = peak * 0.65 + (sum / count) * 0.35;
        // Perceptual tilt: treble has less energy than bass
        let tilt = 1.0 + (b as f32 / (MAX_BANDS - 1) as f32) * 2.2;
        // Gentle log compression so both quiet and loud tracks read clearly
        let v = (raw * tilt * 14.0).clamp(0.0, 1.0).powf(0.68);
        out[b] = v;
    }
    out
}
