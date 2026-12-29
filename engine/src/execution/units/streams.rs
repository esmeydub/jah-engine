//! Bounded request resources, including local read-only files and memory
//! streams. A closed resource retains its PHP identity without its buffer.
use super::*;
use std::io::{Cursor, IsTerminal, Seek, Write};

#[derive(Clone, Copy)]
enum Kind {
    Memory,
    Output,
    File,
    Data,
}

pub(super) struct Stream {
    cursor: Option<Cursor<Vec<u8>>>,
    eof: bool,
    uri: String,
    mode: String,
    kind: Kind,
    stat: Option<[i64; 13]>,
    pub(super) number: i64,
}

impl Stream {
    pub(super) fn open(&self) -> bool {
        self.cursor.is_some()
    }
}

impl Request {
    pub(super) fn resource(&self, value: &V) -> Option<(i64, bool)> {
        let V::Object(id) = value else {
            return None;
        };
        self.streams
            .get(id)
            .map(|stream| (stream.number, stream.open()))
    }

    fn open_stream(&mut self, frame: &Frame, uri: String, mode: String) -> R<V> {
        if self.streams.len() >= 32 {
            return Err("stream limit".into());
        }
        let mut stat = None;
        let (kind, data) = match uri.as_str() {
            "php://stdout" | "php://stderr" if matches!(mode.as_str(), "w" | "wb") => {
                (Kind::Output, Vec::new())
            }
            "php://temp" | "php://memory"
                if matches!(
                    mode.as_str(),
                    "r" | "rb" | "r+" | "w+" | "wb+" | "w+b" | "rw+"
                ) =>
            {
                (Kind::Memory, Vec::new())
            }
            value if value.starts_with("data:") && matches!(mode.as_str(), "r" | "rb") => {
                let (header, data) = value[5..].split_once(',').ok_or("data stream syntax")?;
                if header.ends_with(";base64") {
                    return Err("encoded data stream unsupported".into());
                }
                (Kind::Data, decode_data(data.as_bytes())?)
            }
            value
                if !value.contains("://")
                    && !value.contains(':')
                    && matches!(mode.as_str(), "r" | "rb" | "rt") =>
            {
                let path = match self.path(frame, value) {
                    Ok(path) => path,
                    Err(error) if error == "module not found" => {
                        self.unit_warning(
                            frame,
                            None,
                            &format!(
                                "fopen({uri}): Failed to open stream: No such file or directory"
                            ),
                        )?;
                        return Ok(V::Bool(false));
                    }
                    Err(error) => return Err(error),
                };
                let meta = path.metadata().map_err(|_| "stream metadata")?;
                if !meta.is_file() {
                    return Err("regular stream file required".into());
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    stat = Some([
                        meta.dev() as i64,
                        meta.ino() as i64,
                        i64::from(meta.mode()),
                        meta.nlink() as i64,
                        i64::from(meta.uid()),
                        i64::from(meta.gid()),
                        meta.rdev() as i64,
                        meta.len() as i64,
                        meta.atime(),
                        meta.mtime(),
                        meta.ctime(),
                        meta.blksize() as i64,
                        meta.blocks() as i64,
                    ]);
                }
                (Kind::File, self.read_sized(&path, meta.len())?)
            }
            _ => return Err("unsupported stream mode or wrapper".into()),
        };
        let object = self.heap.object().map_err(|_| "stream limit")?;
        let number = self.next_stream;
        self.next_stream = number.checked_add(1).ok_or("stream identity limit")?;
        self.streams.insert(
            object,
            Stream {
                cursor: Some(Cursor::new(data)),
                eof: false,
                uri,
                mode,
                kind,
                stat,
                number,
            },
        );
        Ok(V::Object(object))
    }

    pub(super) fn stream_operation(&mut self, frame: &Frame, name: &str, args: &[V]) -> R<V> {
        let get = |index| args.get(index).ok_or("missing stream argument");
        let int = |index| match get(index)? {
            V::Int(value) => Ok(*value),
            _ => Err("stream integer argument"),
        };
        if name == "fopen" {
            return self.open_stream(frame, string(get(0)?)?, string(get(1)?)?);
        }
        if name == "is_resource" {
            return Ok(V::Bool(
                self.resource(get(0)?).is_some_and(|(_, open)| open),
            ));
        }
        let V::Object(id) = get(0)? else {
            return Err("stream resource required".into());
        };
        let stream = self.streams.get_mut(id).ok_or("stream resource required")?;
        match name {
            "get_resource_id" => return Ok(V::Int(stream.number)),
            "get_resource_type" => return text(if stream.open() { "stream" } else { "Unknown" }),
            "fclose" => return Ok(V::Bool(stream.cursor.take().is_some())),
            "stream_isatty" => {
                return Ok(V::Bool(match stream.uri.as_str() {
                    "php://stdout" => std::io::stdout().is_terminal(),
                    "php://stderr" => std::io::stderr().is_terminal(),
                    _ => false,
                }))
            }
            _ => {}
        }
        let V::Object(o) = get(0)? else {
            return Err("not a stream".into());
        };
        let mut a = self.array();
        let stream = self.streams.get_mut(o).ok_or("missing stream")?;
        let Stream {
            cursor: file,
            eof,
            uri,
            mode,
            kind,
            stat,
            ..
        } = stream;
        let file = file.as_mut().ok_or("closed stream")?;
        let output = matches!(kind, Kind::Output);
        if output && !matches!(name, "stream_get_meta_data" | "fwrite") {
            return Err("unsupported output stream operation".into());
        }
        match name {
            "feof" => Ok(V::Bool(*eof)),
            "rewind" => {
                *eof = false;
                Ok(V::Bool(file.rewind().is_ok()))
            }
            "fstat" => {
                let names = [
                    "dev", "ino", "mode", "nlink", "uid", "gid", "rdev", "size", "atime", "mtime",
                    "ctime", "blksize", "blocks",
                ];
                let values = stat.unwrap_or([
                    12,
                    0,
                    0o100666,
                    1,
                    0,
                    0,
                    -1,
                    file.get_ref().len() as i64,
                    0,
                    0,
                    0,
                    -1,
                    -1,
                ]);
                for n in values {
                    a.append(V::Int(n)).map_err(|_| "stat")?;
                }
                for (k, n) in names.into_iter().zip(values) {
                    a.set(Key::bytes(k.as_bytes()), V::Int(n))
                        .map_err(|_| "stat")?;
                }
                Ok(V::Array(a))
            }
            "ftell" => Ok(V::Int(file.position() as i64)),
            "fseek" => {
                let offset = int(1)?;
                let origin = if args.len() > 2 { int(2)? } else { 0 };
                let base = match origin {
                    0 => 0,
                    1 => i128::from(file.position()),
                    2 => file.get_ref().len() as i128,
                    _ => return Ok(V::Int(-1)),
                };
                let position = base + i128::from(offset);
                if !(0..=OUTPUT_LIMIT as i128).contains(&position) {
                    return Ok(V::Int(-1));
                }
                file.set_position(position as u64);
                *eof = false;
                Ok(V::Int(0))
            }
            "fgetc" | "fgets" => {
                let limit = if name == "fgetc" {
                    1
                } else if args.len() < 2 || matches!(args[1], V::Null) {
                    OUTPUT_LIMIT
                } else {
                    let length = int(1)?;
                    if length < 1 {
                        return self.native_exception("ValueError",
                            "fgets(): Argument #2 ($length) must be greater than 0".into());
                    }
                    usize::try_from(length - 1).unwrap_or(OUTPUT_LIMIT).min(OUTPUT_LIMIT)
                };
                let start = file.position() as usize;
                let available = file.get_ref().get(start..).unwrap_or(&[]);
                let input = &available[..available.len().min(limit)];
                let length = if name == "fgets" {
                    input.iter().position(|byte| *byte == b'\n').map_or(input.len(), |end| end + 1)
                } else {
                    input.len()
                };
                let hit_end = length < limit && length == available.len()
                    && input.last() != Some(&b'\n');
                *eof |= hit_end;
                if length == 0 {
                    return Ok(V::Bool(false));
                }
                let result = ByteString::from_bytes(&input[..length], OUTPUT_LIMIT).map_err(|_| "stream bytes")?;
                file.set_position((start + length) as u64);
                Ok(V::Bytes(result))
            }
            "fwrite" => {
                let V::Bytes(data) = get(1)? else {
                    return Err("stream data".into());
                };
                if matches!(kind, Kind::File | Kind::Data) {
                    return Ok(V::Bool(false));
                }
                if file.position() as usize + data.len() > OUTPUT_LIMIT {
                    return Err("stream size".into());
                }
                if output {
                    if uri == "php://stderr" {
                        return Err("stderr write unsupported".into());
                    }
                    crate::memory::reserve(&mut self.output, data.len(), OUTPUT_LIMIT)
                        .map_err(|_| "output limit")?;
                    self.output.extend(data.as_bytes());
                    return Ok(V::Int(data.len() as i64));
                }
                file.write_all(data.as_bytes()).map_err(|_| "write")?;
                Ok(V::Int(data.len() as i64))
            }
            "stream_get_meta_data" => {
                for (k, v) in [
                    (
                        "wrapper_type",
                        text(match kind {
                            Kind::File => "plainfile",
                            Kind::Data => "RFC2397",
                            _ => "PHP",
                        })?,
                    ),
                    (
                        "stream_type",
                        text(match kind {
                            Kind::File | Kind::Output => "STDIO",
                            Kind::Data => "RFC2397",
                            Kind::Memory if uri == "php://temp" => "TEMP",
                            Kind::Memory => "MEMORY",
                        })?,
                    ),
                    ("mode", text(mode)?),
                    ("unread_bytes", V::Int(0)),
                    ("seekable", V::Bool(!output)),
                    ("uri", text(uri)?),
                ] {
                    a.set(Key::bytes(k.as_bytes()), v).map_err(|_| "metadata")?;
                }
                Ok(V::Array(a))
            }
            _ => {
                let mut buf = vec![];
                let n = if args.len() > 1 { int(1)? } else { -1 };
                file.take((n as u64).min(OUTPUT_LIMIT as u64))
                    .read_to_end(&mut buf)
                    .map_err(|_| "read")?;
                *eof = n < 0 || buf.len() < n as usize;
                Ok(V::Bytes(
                    ByteString::from_bytes(&buf, OUTPUT_LIMIT).map_err(|_| "stream bytes")?,
                ))
            }
        }
    }
}

fn decode_data(source: &[u8]) -> R<Vec<u8>> {
    if source.len() > SOURCE_LIMIT {
        return Err("data stream size limit".into());
    }
    let mut result = Vec::with_capacity(source.len());
    let mut offset = 0;
    while let Some(&byte) = source.get(offset) {
        if byte == b'%' {
            let digits = source
                .get(offset + 1..offset + 3)
                .ok_or("data stream escape")?;
            let hex = std::str::from_utf8(digits).map_err(|_| "data stream escape")?;
            result.push(u8::from_str_radix(hex, 16).map_err(|_| "data stream escape")?);
            offset += 3;
        } else {
            result.push(byte);
            offset += 1;
        }
    }
    Ok(result)
}
