use std::io::Cursor;
use std::sync::Arc;
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{Decoder, DecoderOptions},
    errors::Error,
    formats::{FormatReader, Track},
    io::{MediaSource, MediaSourceStream, ReadOnlySource},
    probe::Hint,
};

// Share the original allocation with Symphonia, which requires an owned reader.
struct Bytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

pub(crate) fn audio_decoder(format: &dyn FormatReader) -> Option<(&Track, Box<dyn Decoder>)> {
    format.tracks().iter().find_map(|track| {
        symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .ok()
            .map(|decoder| (track, decoder))
    })
}

fn has_signal(source: Box<dyn MediaSource>) -> bool {
    let reader = MediaSourceStream::new(source, Default::default());
    let Ok(probed) = symphonia::default::get_probe().format(
        &Hint::new(),
        reader,
        &Default::default(),
        &Default::default(),
    ) else {
        return false;
    };
    let mut format = probed.format;
    let Some((track, mut decoder)) = audio_decoder(&*format) else {
        return false;
    };
    let id = track.id;
    let mut buffer: Option<SampleBuffer<f32>> = None;
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(audio) => audio,
            Err(Error::DecodeError(_)) => continue,
            Err(_) => return false,
        };
        let capacity = decoded.capacity() * decoded.spec().channels.count();
        if buffer.as_ref().is_none_or(|b| b.capacity() < capacity) {
            buffer = Some(SampleBuffer::<f32>::new(
                decoded.capacity() as u64,
                *decoded.spec(),
            ));
        }
        let pcm = buffer.as_mut().unwrap();
        pcm.copy_interleaved_ref(decoded);
        // Below a single 16-bit PCM step. Check each channel before device volume or effects.
        if pcm
            .samples()
            .iter()
            .any(|v| v.is_finite() && v.abs() > 0.00001)
        {
            return true;
        }
    }
    false
}

// An incomplete MP4 must be probed like a stream. A seekable reader tries to
// inspect fragments beyond the bytes received so far.
pub(crate) async fn audible_prefix(bytes: Vec<u8>) -> bool {
    tokio::task::spawn_blocking(move || {
        has_signal(Box::new(ReadOnlySource::new(Cursor::new(bytes))))
    })
    .await
    .unwrap_or(false)
}

pub(crate) async fn audible(bytes: Arc<Vec<u8>>) -> anyhow::Result<Arc<Vec<u8>>> {
    tokio::task::spawn_blocking(move || {
        anyhow::ensure!(
            has_signal(Box::new(Cursor::new(Bytes(bytes.clone())))),
            "The recording contains no playable audio signal"
        );
        Ok(bytes)
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_silence_without_rejecting_quiet_intros() {
        let check = |bytes: &[u8]| has_signal(Box::new(Cursor::new(bytes.to_vec())));
        assert!(!check(include_bytes!("../tests/fixtures/silent.flac")));
        assert!(!check(b"not an audio file"));
        assert!(check(include_bytes!("../tests/fixtures/quiet-intro.flac")));
    }
}
