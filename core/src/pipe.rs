//! Messages with the app. Stage 1.2 has the line reader; the threads come in Stage 1.3.

use crate::proto::MAX_LINE;
use std::io::{self, BufRead};

#[derive(Debug, PartialEq)]
pub enum Line {
    /// A whole line, without its newline. A last line with no newline counts.
    Whole(Vec<u8>),
    /// Over MAX_LINE: everything up to the next newline was thrown away unread.
    TooBig,
    /// The app closed the pipe.
    End,
}

/// Reads the next line, holding at most MAX_LINE bytes however long the line is.
pub fn read_line<R: BufRead>(r: &mut R) -> io::Result<Line> {
    let mut buf = Vec::new();
    let mut too_big = false;
    loop {
        let chunk = match r.fill_buf() {
            Ok(c) => c,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            return Ok(match (too_big, buf.is_empty()) {
                (true, _) => Line::TooBig,
                (false, true) => Line::End,
                (false, false) => Line::Whole(buf),
            });
        }
        let (part, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (&chunk[..i], i + 1),
            None => (chunk, chunk.len()),
        };
        let ends = done > part.len();
        if !too_big && buf.len() + part.len() > MAX_LINE {
            too_big = true;
            buf = Vec::new();
        }
        if !too_big {
            buf.extend_from_slice(part);
        }
        r.consume(done);
        if ends {
            return Ok(if too_big { Line::TooBig } else { Line::Whole(buf) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::tests::Rng;
    use std::io::{BufReader, Read};

    /// Hands out its bytes in pieces of the given sizes, as a pipe might.
    struct Pieces {
        data: Vec<u8>,
        at: usize,
        sizes: Vec<usize>,
    }

    impl Read for Pieces {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let want = self.sizes.get(self.at % self.sizes.len().max(1)).copied().unwrap_or(1);
            let n = want.max(1).min(out.len()).min(self.data.len());
            out[..n].copy_from_slice(&self.data[..n]);
            self.data.drain(..n);
            self.at += 1;
            Ok(n)
        }
    }

    fn all_lines(data: &[u8], sizes: Vec<usize>, buffer: usize) -> Vec<Line> {
        let mut r = BufReader::with_capacity(buffer, Pieces { data: data.to_vec(), at: 0, sizes });
        let mut out = Vec::new();
        loop {
            match read_line(&mut r).unwrap() {
                Line::End => return out,
                l => out.push(l),
            }
        }
    }

    /// What read_line should give, worked out the simple way.
    fn expected(data: &[u8]) -> Vec<Line> {
        let mut lines: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        lines.into_iter().map(|l| if l.len() > MAX_LINE { Line::TooBig } else { Line::Whole(l.to_vec()) }).collect()
    }

    #[test]
    fn exactly_the_limit_passes_and_one_more_byte_does_not() {
        let mut data = vec![b'a'; MAX_LINE];
        data.push(b'\n');
        data.extend(vec![b'b'; MAX_LINE + 1]);
        data.extend(b"\n{}\n");
        let got = all_lines(&data, vec![4096], 8192);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], Line::Whole(vec![b'a'; MAX_LINE]));
        assert_eq!(got[1], Line::TooBig);
        assert_eq!(got[2], Line::Whole(b"{}".to_vec()));
    }

    #[test]
    fn a_huge_line_is_not_held() {
        let mut data = vec![b'x'; 8 * MAX_LINE];
        data.extend(b"\nok\n");
        assert_eq!(all_lines(&data, vec![65536], 65536), vec![Line::TooBig, Line::Whole(b"ok".to_vec())]);
    }

    #[test]
    fn empty_lines_and_a_last_line_without_newline() {
        let got = all_lines(b"\n\nlast", vec![1], 1);
        assert_eq!(got, vec![Line::Whole(vec![]), Line::Whole(vec![]), Line::Whole(b"last".to_vec())]);
    }

    #[test]
    fn random_pieces_give_the_same_lines() {
        let mut rng = Rng(0x5eed_1e55);
        for _ in 0..200 {
            let mut data = Vec::new();
            for _ in 0..rng.below(6) {
                let len = match rng.below(4) {
                    0 => MAX_LINE + rng.below(3) as usize - 1,
                    1 => rng.below(70_000) as usize,
                    _ => rng.below(40) as usize,
                };
                data.extend((0..len).map(|_| b'a' + rng.below(26) as u8));
                data.push(b'\n');
            }
            let sizes = (0..5).map(|_| 1 + rng.below(100_000) as usize).collect();
            let buffer = 1 + rng.below(70_000) as usize;
            assert_eq!(all_lines(&data, sizes, buffer), expected(&data));
        }
    }
}
