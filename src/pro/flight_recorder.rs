use crate::model::{FlightFrame, FlightTraceFile, SystemInventory};
use chrono::Local;
use std::collections::VecDeque;

/// Stores up to 3,600 frames (~1 hour at 1 Hz) of full system + top-process telemetry
/// for TMOG Pro-style time-travel scrubbing, spike forensics, and `.hwtrace` replay!
pub const MAX_FLIGHT_FRAMES: usize = 3600;

pub struct FlightRecorder {
    pub frames: VecDeque<FlightFrame>,
    pub was_paused: bool,
}

impl Default for FlightRecorder {
    fn default() -> Self {
        Self {
            frames: VecDeque::with_capacity(600),
            was_paused: false,
        }
    }
}

impl FlightRecorder {
    pub fn push_frame(&mut self, mut frame: FlightFrame) {
        if self.was_paused {
            frame.paused_gap = true;
            self.was_paused = false;
        }
        if self.frames.len() >= MAX_FLIGHT_FRAMES {
            self.frames.pop_front();
        }
        self.frames.push_back(frame);
    }

    pub fn mark_paused(&mut self) {
        self.was_paused = true;
    }

    pub fn clear(&mut self) {
        self.frames.clear();
        self.was_paused = false;
    }

    pub fn save_trace(&self, path: &str, inv: &SystemInventory) -> Result<usize, String> {
        let trace = FlightTraceFile {
            format: "hwforge-flight-trace-v1".to_string(),
            hostname: inv.computer_name.clone(),
            cpu_brand: inv.cpu.brand.clone(),
            exported_at: Local::now(),
            frames: self.frames.iter().cloned().collect(),
        };
        let count = trace.frames.len();
        let json = serde_json::to_string(&trace).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| format!("Failed saving trace '{path}': {e}"))?;
        Ok(count)
    }

    pub fn load_trace(path: &str) -> Result<FlightTraceFile, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("Failed reading trace '{path}': {e}"))?;
        serde_json::from_str::<FlightTraceFile>(&text)
            .map_err(|e| format!("Invalid .hwtrace file: {e}"))
    }
}
