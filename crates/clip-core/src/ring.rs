//! Anel de bytes em arquivo temporário (ADR 0003). Uma thread escreve; as de salvamento leem ao mesmo
//! tempo e descobrem, depois de ler, se o trecho foi sobrescrito.

use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::fs::{FileExt, OpenOptionsExt},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc,
    },
};

// Sem FILE_ATTRIBUTE_TEMPORARY de propósito: medido, ele aumentou a escrita no disco (ADR 0003).
const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;

/// Posição desde o início da gravação; no arquivo, módulo a capacidade. Nunca se repete, então dá
/// para saber se um trecho ainda existe sem contar voltas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    start: u64,
    len: u32,
}

pub struct Ring {
    reader: RingReader,
    head: u64,
}

#[derive(Clone)]
pub struct RingReader {
    file: Arc<File>,
    capacity: u64,
    /// Fim do que já foi escrito **ou está sendo**: avança antes da escrita.
    claimed: Arc<AtomicU64>,
}

impl Ring {
    pub fn create(capacity: u64) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ocs-clips-{}-{number}.buffer", std::process::id()));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .open(path)?;
        Ok(Self { reader: RingReader { file: Arc::new(file), capacity, claimed: Arc::default() }, head: 0 })
    }

    pub fn write(&mut self, data: &[u8]) -> io::Result<Span> {
        let (length, capacity) = (data.len() as u64, self.reader.capacity);
        if length > capacity {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "quadro maior que o anel"));
        }
        // Um quadro nunca é partido: o que não cabe no fim começa na volta seguinte.
        if self.head % capacity + length > capacity {
            self.head = self.head.next_multiple_of(capacity);
        }
        let start = self.head;
        self.head += length;
        self.reader.claimed.store(self.head, Ordering::SeqCst);
        self.reader.write_all(data, start % capacity)?;
        Ok(Span { start, len: length as u32 })
    }

    pub fn reader(&self) -> &RingReader {
        &self.reader
    }
}

impl RingReader {
    pub fn is_intact(&self, span: Span) -> bool {
        self.claimed.load(Ordering::SeqCst) <= span.start + self.capacity
    }

    /// `Ok(false)`: o trecho foi sobrescrito e `out` não presta.
    pub fn read(&self, span: Span, out: &mut Vec<u8>) -> io::Result<bool> {
        out.resize(span.len as usize, 0);
        let mut done = 0;
        while done < out.len() {
            match self.file.seek_read(&mut out[done..], span.start % self.capacity + done as u64)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n => done += n,
            }
        }
        Ok(self.is_intact(span))
    }

    fn write_all(&self, mut data: &[u8], mut offset: u64) -> io::Result<()> {
        while !data.is_empty() {
            let n = self.file.seek_write(data, offset)?;
            if n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            data = &data[n..];
            offset += n as u64;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_detects_overwrite() {
        let mut ring = Ring::create(10).unwrap();
        let first = ring.write(&[1; 4]).unwrap();
        let second = ring.write(&[2; 4]).unwrap();
        // Não cabe nos 2 bytes finais: vai para o começo, em cima do primeiro.
        let third = ring.write(&[3; 4]).unwrap();
        let (reader, mut out) = (ring.reader().clone(), Vec::new());
        assert!(!reader.read(first, &mut out).unwrap());
        assert!(reader.read(second, &mut out).unwrap());
        assert_eq!(out, [2; 4]);
        assert!(reader.read(third, &mut out).unwrap());
        assert_eq!(out, [3; 4]);
        assert!(ring.write(&[0; 11]).is_err());
    }
}
