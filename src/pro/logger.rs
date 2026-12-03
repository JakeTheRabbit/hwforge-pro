use crate::model::SensorReading;
use chrono::Local;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};

pub struct SensorLogger {
    path: String,
    writer: BufWriter<File>,
    header_written: bool,
    jsonl_mode: bool,
    log_format: u8, // 0 = HWiNFO standard CSV, 1 = concatenated "Sensor|Reading"
    column_ids: Vec<String>,
    pub rows_written: u64,
}

impl SensorLogger {
    pub fn start(path: &str, log_format: u8) -> Result<Self, String> {
        let jsonl_mode = path.to_lowercase().ends_with(".jsonl") || path.to_lowercase().ends_with(".ndjson");
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .map_err(|e| format!("Failed to open log file '{path}': {e}"))?;
        Ok(Self {
            path: path.to_string(),
            writer: BufWriter::new(file),
            header_written: false,
            jsonl_mode,
            log_format,
            column_ids: Vec::new(),
            rows_written: 0,
        })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn write_row(&mut self, ordered_readings: &[&SensorReading]) -> Result<(), String> {
        let now = Local::now();
        if self.jsonl_mode {
            let mut map = serde_json::Map::new();
            map.insert("timestamp".to_string(), serde_json::Value::String(now.to_rfc3339()));
            for r in ordered_readings {
                map.insert(r.id.clone(), serde_json::json!(r.current));
            }
            let line = serde_json::to_string(&map).map_err(|e| e.to_string())?;
            writeln!(self.writer, "{line}").map_err(|e| e.to_string())?;
            self.writer.flush().map_err(|e| e.to_string())?;
            self.rows_written += 1;
            return Ok(());
        }

        if !self.header_written {
            self.column_ids = ordered_readings.iter().map(|r| r.id.clone()).collect();
            let mut header = vec!["Date".to_string(), "Time".to_string()];
            for r in ordered_readings {
                let col = if self.log_format == 1 {
                    format!("{}|{} [{}]", r.group_name, r.label, r.unit)
                } else {
                    format!("{} [{}]", r.label, r.unit)
                };
                header.push(csv_escape(&col));
            }
            writeln!(self.writer, "{}", header.join(",")).map_err(|e| e.to_string())?;
            self.header_written = true;
        }

        let by_id: std::collections::HashMap<&str, &SensorReading> =
            ordered_readings.iter().map(|r| (r.id.as_str(), *r)).collect();

        let mut row = vec![
            now.format("%Y-%m-%d").to_string(),
            now.format("%H:%M:%S%.3f").to_string(),
        ];
        for id in &self.column_ids {
            if let Some(r) = by_id.get(id.as_str()) {
                row.push(format!("{:.3}", r.current));
            } else {
                row.push(String::new());
            }
        }
        writeln!(self.writer, "{}", row.join(",")).map_err(|e| e.to_string())?;
        self.writer.flush().map_err(|e| e.to_string())?;
        self.rows_written += 1;
        Ok(())
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
