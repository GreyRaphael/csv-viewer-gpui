use std::cmp::Ordering;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Parsed tabular CSV/TSV dataset with estimated column widths.
pub struct CsvData {
    pub file_name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub col_widths: Vec<f32>,
}

impl CsvData {
    /// Load and parse a CSV or TSV file from disk.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());

        let delimiter = if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tsv"))
        {
            b'\t'
        } else {
            b','
        };

        let file = File::open(path).map_err(|e| format!("Failed to open {file_name}: {e}"))?;
        Self::from_reader(file_name, delimiter, file)
    }

    /// Parse CSV/TSV data from an arbitrary reader using the given delimiter.
    pub fn from_reader<R: Read>(
        file_name: String,
        delimiter: u8,
        reader: R,
    ) -> Result<Self, String> {
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(true)
            .flexible(true)
            .from_reader(reader);

        let headers: Vec<String> = rdr
            .headers()
            .map_err(|e| format!("Failed to read CSV headers: {e}"))?
            .iter()
            .map(ToOwned::to_owned)
            .collect();

        if headers.is_empty() {
            return Err("CSV 文件为空或缺少表头".to_string());
        }

        let rows: Vec<Vec<String>> = rdr
            .records()
            .filter_map(Result::ok)
            .map(|record| record.iter().map(ToOwned::to_owned).collect())
            .collect();

        let col_widths = estimate_col_widths(&headers, &rows);

        Ok(Self {
            file_name,
            headers,
            rows,
            col_widths,
        })
    }
}

/// Estimate initial column widths (in pixels) from headers and the first 50 rows.
fn estimate_col_widths(headers: &[String], rows: &[Vec<String>]) -> Vec<f32> {
    let mut max_chars: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in rows.iter().take(50) {
        for (col_ix, cell) in row.iter().enumerate() {
            if let Some(max_len) = max_chars.get_mut(col_ix) {
                *max_len = (*max_len).max(cell.chars().count());
            }
        }
    }

    max_chars
        .into_iter()
        .map(|chars| (chars as f32 * 8.5 + 32.0).clamp(80.0, 280.0))
        .collect()
}

/// Compare two cell strings numerically when both parse as finite `f64`,
/// otherwise fall back to case-insensitive ASCII ordering with exact tie-breaking.
pub fn compare_cells(a: &str, b: &str) -> Ordering {
    let ta = a.trim();
    let tb = b.trim();
    if let (Ok(na), Ok(nb)) = (ta.parse::<f64>(), tb.parse::<f64>())
        && na.is_finite()
        && nb.is_finite()
    {
        return na.total_cmp(&nb);
    }

    ta.to_ascii_lowercase()
        .cmp(&tb.to_ascii_lowercase())
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_csv_and_estimates_widths() {
        let input =
            "symbol,name,price\nAAPL,Apple Inc.,189.50\nNVDA,NVIDIA Corporation Long Name,875.30\n";
        let data = CsvData::from_reader("stocks.csv".into(), b',', input.as_bytes()).unwrap();

        assert_eq!(data.file_name, "stocks.csv");
        assert_eq!(data.headers, vec!["symbol", "name", "price"]);
        assert_eq!(data.rows.len(), 2);
        assert_eq!(data.rows[0], vec!["AAPL", "Apple Inc.", "189.50"]);
        assert_eq!(data.col_widths.len(), 3);
        assert!(data.col_widths[0] >= 80.0);
        assert!(data.col_widths[1] <= 280.0);
        assert!(data.col_widths[1] > data.col_widths[0]);
    }

    #[test]
    fn parses_tsv_with_tab_delimiter() {
        let input = "col_a\tcol_b\n1\thello\n2\tworld\n";
        let data = CsvData::from_reader("data.tsv".into(), b'\t', input.as_bytes()).unwrap();

        assert_eq!(data.headers, vec!["col_a", "col_b"]);
        assert_eq!(data.rows, vec![vec!["1", "hello"], vec!["2", "world"]]);
    }

    #[test]
    fn rejects_empty_input() {
        let err = CsvData::from_reader("empty.csv".into(), b',', "".as_bytes())
            .err()
            .unwrap();
        assert!(err.contains("为空"));
    }

    #[test]
    fn compares_numbers_and_text_smartly() {
        assert_eq!(compare_cells("2", "10"), Ordering::Less);
        assert_eq!(compare_cells(" -1.5 ", "0.25"), Ordering::Less);
        assert_eq!(compare_cells("10.0", "10"), Ordering::Equal);
        assert_eq!(compare_cells("apple", "Banana"), Ordering::Less);
        assert_eq!(compare_cells("ABC", "abc"), Ordering::Less);
        assert_eq!(compare_cells("NaN", "inf"), Ordering::Greater);
    }
}
