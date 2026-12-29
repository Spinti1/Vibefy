use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Condvar, Mutex};
use symphonia::core::io::MediaSource;

// Probe earlier, but only publish after both a complete movie header and decoded signal.
pub(crate) const FIRST_PROBE: usize = 32 * 1024;

#[derive(Default)]
struct Data {
    bytes: Arc<Vec<u8>>,
    complete: bool,
    aborted: bool,
}

#[derive(Default)]
pub(crate) struct Transfer(Arc<(Mutex<Data>, Condvar)>);

impl Transfer {
    pub fn append(&self, chunk: &[u8]) -> io::Result<usize> {
        let mut data = self.0.0.lock().unwrap();
        if data.bytes.len().saturating_add(chunk.len()) > 128 * 1024 * 1024 {
            return Err(io::Error::other("Audio exceeds 128 MB"));
        }
        Arc::make_mut(&mut data.bytes).extend_from_slice(chunk);
        self.0.1.notify_all();
        Ok(data.bytes.len())
    }

    pub fn reader_if_ready(&self) -> Option<Box<dyn MediaSource>> {
        let data = self.0.0.lock().unwrap();
        let bytes = data.bytes.as_slice();
        if bytes.len() < FIRST_PROBE || bytes.get(4..8)? != b"ftyp" {
            return None;
        }
        // Files with the sample table at the end must use the fully buffered path.
        let mut atoms = bytes;
        let mut has_movie = false;
        while atoms.len() >= 8 {
            let kind = &atoms[4..8];
            if kind == b"mdat" || kind == b"moof" {
                return has_movie.then(|| self.reader());
            }
            let size = u32::from_be_bytes(atoms[..4].try_into().ok()?) as usize;
            if size < 8 {
                return None;
            }
            atoms = atoms.get(size..)?;
            has_movie |= kind == b"moov";
        }
        None
    }

    pub fn prefix(&self) -> Vec<u8> {
        self.0.0.lock().unwrap().bytes.as_slice().to_vec()
    }

    pub fn reader(&self) -> Box<dyn MediaSource> {
        Box::new(Reader {
            data: self.0.clone(),
            pos: 0,
        })
    }

    pub fn finish(self) -> Arc<Vec<u8>> {
        let mut data = self.0.0.lock().unwrap();
        data.complete = true;
        self.0.1.notify_all();
        data.bytes.clone()
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        let mut data = self.0.0.lock().unwrap();
        data.aborted = !data.complete;
        self.0.1.notify_all();
    }
}

struct Reader {
    data: Arc<(Mutex<Data>, Condvar)>,
    pos: u64,
}

impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let (lock, changed) = &*self.data;
        let data = changed
            .wait_while(lock.lock().unwrap(), |d| {
                !d.complete && !d.aborted && self.pos >= d.bytes.len() as u64
            })
            .unwrap();
        if data.aborted {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "Audio transfer interrupted",
            ));
        }
        let start = self.pos.min(data.bytes.len() as u64) as usize;
        let count = out.len().min(data.bytes.len() - start);
        out[..count].copy_from_slice(&data.bytes[start..start + count]);
        self.pos += count as u64;
        Ok(count)
    }
}

impl Seek for Reader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.pos = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => self.byte_len().and_then(|len| len.checked_add_signed(n)),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid seek position"))?;
        Ok(self.pos)
    }
}

impl MediaSource for Reader {
    fn is_seekable(&self) -> bool {
        self.byte_len().is_some()
    }
    fn byte_len(&self) -> Option<u64> {
        let data = self.data.0.lock().unwrap();
        data.complete.then_some(data.bytes.len() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefix() -> Vec<u8> {
        let mut bytes = vec![
            0, 0, 0, 8, b'f', b't', b'y', b'p', 0, 0, 0, 8, b'm', b'o', b'o', b'v', 0, 1, 1, 0,
            b'm', b'd', b'a', b't',
        ];
        bytes.resize(65536, 11);
        bytes
    }

    #[test]
    fn reads_before_completion_then_seeks_across_the_whole_recording() {
        let transfer = Transfer::default();
        let bytes = prefix();
        transfer.append(&bytes).unwrap();
        let mut reader = transfer.reader_if_ready().unwrap();
        let mut first = vec![0; bytes.len()];
        reader.read_exact(&mut first).unwrap();
        assert_eq!(first, bytes);
        transfer.append(&[29; 256]).unwrap();
        transfer.finish();
        reader.seek(SeekFrom::End(-2)).unwrap();
        let mut end = Vec::new();
        reader.read_to_end(&mut end).unwrap();
        assert_eq!(end, [29, 29]);
    }

    #[test]
    fn incomplete_headers_wait_and_cancelled_readers_receive_an_error() {
        let transfer = Transfer::default();
        let mut late = prefix();
        late[12..16].copy_from_slice(b"free");
        transfer.append(&late).unwrap();
        assert!(transfer.reader_if_ready().is_none());
        let transfer = Transfer::default();
        transfer.append(&prefix()).unwrap();
        let mut reader = transfer.reader_if_ready().unwrap();
        reader.seek(SeekFrom::Start(65536)).unwrap();
        let blocked = std::thread::spawn(move || reader.read(&mut [0]).unwrap_err().kind());
        drop(transfer);
        assert_eq!(blocked.join().unwrap(), io::ErrorKind::ConnectionAborted);
    }
}
