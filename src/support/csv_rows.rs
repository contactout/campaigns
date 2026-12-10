//! A small CSV reader that reports where each row ends, so an import can stop after a batch and resume
//! from that byte offset, as the PHP `CsvRows` did with `fgetcsv` and `ftell`...

/// One non-blank row: its 1-based line number, its trimmed cells, and the byte offset just after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvRow {
    pub line: i64,
    pub values: Vec<String>,
    pub end: usize,
}

pub struct CsvRows<'a> {
    bytes: &'a [u8],
    position: usize,
    line: i64,
}

impl<'a> CsvRows<'a> {
    /// Reads rows from `offset`, numbering the first one `line + 1`. A leading UTF-8 byte order mark
    /// is skipped when reading from the start.
    pub fn new(bytes: &'a [u8], offset: usize, line: i64) -> Self {
        let position = if offset > 0 {
            offset
        } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };

        Self { bytes, position, line }
    }

    /// The header: the first non-blank row.
    pub fn header(bytes: &'a [u8]) -> Vec<String> {
        Self::new(bytes, 0, 0).next().map(|row| row.values).unwrap_or_default()
    }
}

impl Iterator for CsvRows<'_> {
    type Item = CsvRow;

    fn next(&mut self) -> Option<CsvRow> {
        loop {
            if self.position >= self.bytes.len() {
                return None;
            }

            let mut cells: Vec<Vec<u8>> = Vec::new();
            let mut cell: Vec<u8> = Vec::new();
            let mut quoted = false;
            let mut in_quotes = false;
            let mut index = self.position;

            while index < self.bytes.len() {
                let byte = self.bytes[index];

                if in_quotes {
                    if byte == b'"' {
                        if self.bytes.get(index + 1) == Some(&b'"') {
                            cell.push(b'"');
                            index += 2;
                        } else {
                            in_quotes = false;
                            index += 1;
                        }
                    } else {
                        cell.push(byte);
                        index += 1;
                    }

                    continue;
                }

                match byte {
                    b'"' if cell.is_empty() => {
                        quoted = true;
                        in_quotes = true;
                        index += 1;
                    }
                    b',' => {
                        cells.push(std::mem::take(&mut cell));
                        index += 1;
                    }
                    b'\n' => {
                        index += 1;
                        break;
                    }
                    b'\r' => {
                        index += 1;

                        if self.bytes.get(index) == Some(&b'\n') {
                            index += 1;
                        }

                        break;
                    }
                    _ => {
                        cell.push(byte);
                        index += 1;
                    }
                }
            }

            self.position = index;
            self.line += 1;

            if cells.is_empty() && cell.is_empty() && !quoted {
                continue;
            }

            cells.push(cell);

            return Some(CsvRow {
                line: self.line,
                values: cells
                    .iter()
                    .map(|cell| String::from_utf8_lossy(cell).trim().to_owned())
                    .collect(),
                end: index,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_quoted_cells_blank_lines_and_offsets() {
        let csv = "\u{feff}name,email\r\n\"Ada, L\",ada@example.com\n\n\"Multi\nline\",\"say \"\"hi\"\"\"\n";
        let rows: Vec<CsvRow> = CsvRows::new(csv.as_bytes(), 0, 0).collect();

        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].values, ["name", "email"]);
        assert_eq!(rows[1].values, ["Ada, L", "ada@example.com"]);
        assert_eq!(rows[1].line, 2);
        assert_eq!(rows[2].line, 4);
        assert_eq!(rows[2].values, ["Multi\nline", "say \"hi\""]);

        let resumed: Vec<CsvRow> = CsvRows::new(csv.as_bytes(), rows[0].end, rows[0].line).collect();

        assert_eq!(resumed, rows[1..]);
    }
}
