use crate::model::{SystemInventory, TelemetrySnapshot};
use crate::sensors::proc_poll::set_priority_verified;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    OpenProcess, SetProcessAffinityMask, PROCESS_SET_INFORMATION,
};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerPlanInfo {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreAffinityPreset {
    AllCores,
    PCoresOnly,
    ECoresOnly,
}

impl CoreAffinityPreset {
    pub fn label(self) -> &'static str {
        match self {
            CoreAffinityPreset::AllCores => "All Cores",
            CoreAffinityPreset::PCoresOnly => "P-Cores Only (Performance)",
            CoreAffinityPreset::ECoresOnly => "E-Cores Only (Eco / Background)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomatorRule {
    pub id: String,
    pub process_pattern: String, // substring match e.g. "chrome.exe" or "docker"
    pub affinity: CoreAffinityPreset,
    pub priority: String,        // "Unchanged" | "Idle" | "Below Normal" | "Normal" | "Above Normal" | "High"
    pub power_plan_guid: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutomatorLogEntry {
    pub timestamp: String,
    pub process: String,
    pub action: String,
    pub result: String,
}

pub struct AutomatorEngine {
    pub power_plans: Vec<PowerPlanInfo>,
    pub rules: Vec<AutomatorRule>,
    pub log: VecDeque<AutomatorLogEntry>,
    pub auto_enforce: bool,
    pub p_core_mask: usize,
    pub e_core_mask: usize,
    pub all_core_mask: usize,
    last_enforce: Instant,
    applied_pid_rules: HashMap<(u32, u64, String), Instant>,
}

impl AutomatorEngine {
    pub fn new(inv: &SystemInventory) -> Self {
        let (p_mask, e_mask, all_mask) = compute_hybrid_masks(inv);
        let rules = load_automator_rules();
        let plans = enumerate_power_plans();
        Self {
            power_plans: plans,
            rules,
            log: VecDeque::with_capacity(150),
            auto_enforce: true,
            p_core_mask: p_mask,
            e_core_mask: e_mask,
            all_core_mask: all_mask,
            last_enforce: Instant::now(),
            applied_pid_rules: HashMap::new(),
        }
    }

    pub fn refresh_power_plans(&mut self) {
        self.power_plans = enumerate_power_plans();
    }

    pub fn set_active_power_plan(&mut self, guid: &str, name: &str) -> Result<(), String> {
        let out = Command::new("powercfg.exe")
            .args(["/setactive", guid])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            self.refresh_power_plans();
            self.push_log("Windows Power Plan", &format!("Activated '{name}'"), "OK");
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            self.push_log("Windows Power Plan", &format!("Activate '{name}'"), &err);
            Err(err)
        }
    }

    pub fn apply_affinity_now(
        &mut self,
        pid: u32,
        proc_name: &str,
        preset: CoreAffinityPreset,
    ) -> Result<(), String> {
        let mask = match preset {
            CoreAffinityPreset::AllCores => self.all_core_mask,
            CoreAffinityPreset::PCoresOnly => {
                if self.p_core_mask != 0 { self.p_core_mask } else { self.all_core_mask }
            }
            CoreAffinityPreset::ECoresOnly => {
                if self.e_core_mask != 0 { self.e_core_mask } else { self.all_core_mask }
            }
        };
        set_process_affinity_mask(pid, mask)?;
        self.push_log(
            &format!("{proc_name} (PID {pid})"),
            &format!("Affinity -> {} (0x{mask:X})", preset.label()),
            "OK",
        );
        Ok(())
    }

    pub fn add_rule(&mut self, rule: AutomatorRule) {
        self.rules.push(rule);
        let _ = save_automator_rules(&self.rules);
    }

    pub fn delete_rule(&mut self, id: &str) {
        self.rules.retain(|r| r.id != id);
        let _ = save_automator_rules(&self.rules);
    }

    pub fn save_rules(&self) {
        let _ = save_automator_rules(&self.rules);
    }

    /// Periodically enforces enabled rules (every 3s) without spamming the OS or log.
    pub fn tick_enforce(&mut self, snap: &TelemetrySnapshot) {
        if !self.auto_enforce || self.rules.is_empty() || self.last_enforce.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_enforce = Instant::now();
        let now = Instant::now();

        let enabled_rules: Vec<AutomatorRule> =
            self.rules.iter().filter(|r| r.enabled && !r.process_pattern.trim().is_empty()).cloned().collect();

        for rule in &enabled_rules {
            let pat = rule.process_pattern.trim().to_lowercase();
            for proc in &snap.top_processes {
                if proc.is_self || !proc.name.to_lowercase().contains(&pat) {
                    continue;
                }
                let key = (proc.pid, proc.creation_time, rule.id.clone());
                if let Some(&prev) = self.applied_pid_rules.get(&key) {
                    if now.duration_since(prev) < Duration::from_secs(60) {
                        continue;
                    }
                }
                self.applied_pid_rules.insert(key, now);

                // 1. Apply affinity
                let _ = self.apply_affinity_now(proc.pid, &proc.name, rule.affinity);

                // 2. Apply priority if requested
                if rule.priority != "Unchanged" {
                    let res = set_priority_verified(proc.pid, proc.creation_time, &rule.priority);
                    self.push_log(
                        &format!("{} (PID {})", proc.name, proc.pid),
                        &format!("Priority -> {}", rule.priority),
                        if res.is_ok() { "OK" } else { "Denied (protected)" },
                    );
                }

                // 3. Switch Power Plan if specified & not already active
                if let Some(ref guid) = rule.power_plan_guid {
                    let already = self.power_plans.iter().any(|p| p.guid == *guid && p.active);
                    if !already {
                        let pname = self
                            .power_plans
                            .iter()
                            .find(|p| p.guid == *guid)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| guid.clone());
                        let _ = self.set_active_power_plan(guid, &pname);
                    }
                }
            }
        }
    }

    fn push_log(&mut self, process: &str, action: &str, result: &str) {
        self.log.push_front(AutomatorLogEntry {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            process: process.to_string(),
            action: action.to_string(),
            result: result.to_string(),
        });
        while self.log.len() > 120 {
            self.log.pop_back();
        }
    }
}

pub fn compute_hybrid_masks(inv: &SystemInventory) -> (usize, usize, usize) {
    let n = inv.cpu.logical_processors.min(usize::BITS as usize);
    let mut p_mask = 0usize;
    let mut e_mask = 0usize;
    let mut all_mask = 0usize;

    for i in 0..n {
        let bit = 1usize << i;
        all_mask |= bit;
        if inv.cpu.is_hybrid {
            if let Some(entry) = inv.cpu.core_topology.get(i) {
                if entry.efficiency_class == 0 {
                    e_mask |= bit;
                } else {
                    p_mask |= bit;
                }
            }
        } else {
            p_mask |= bit;
        }
    }
    if p_mask == 0 {
        p_mask = all_mask;
    }
    (p_mask, e_mask, all_mask)
}

pub fn set_process_affinity_mask(pid: u32, mask: usize) -> Result<(), String> {
    if mask == 0 {
        return Err("Empty CPU affinity mask".into());
    }
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION, false, pid)
            .map_err(|e| format!("OpenProcess denied (PID {pid}): {e}"))?;
        let res = SetProcessAffinityMask(h, mask);
        let _ = CloseHandle(h);
        res.map_err(|e| format!("SetProcessAffinityMask failed: {e}"))
    }
}

pub fn enumerate_power_plans() -> Vec<PowerPlanInfo> {
    let mut plans = Vec::new();
    let Ok(out) = Command::new("powercfg.exe")
        .args(["/list"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return plans;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        // Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *
        if let Some(after_colon) = line.split("GUID:").nth(1) {
            let trimmed = after_colon.trim();
            let guid = trimmed.split_whitespace().next().unwrap_or("").to_string();
            let active = line.trim_end().ends_with('*');
            let name = line
                .split('(')
                .nth(1)
                .and_then(|s| s.split(')').next())
                .unwrap_or("Power Plan")
                .trim()
                .to_string();
            if guid.len() >= 32 {
                plans.push(PowerPlanInfo { guid, name, active });
            }
        }
    }
    plans
}

fn rules_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .or_else(|_| std::env::var("LOCALAPPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("HWForge").join("automator_rules.json")
}

fn load_automator_rules() -> Vec<AutomatorRule> {
    if let Ok(txt) = std::fs::read_to_string(rules_path()) {
        if let Ok(r) = serde_json::from_str::<Vec<AutomatorRule>>(&txt) {
            return r;
        }
    }
    // Helpful disabled starter templates so the user sees immediate examples
    vec![
        AutomatorRule {
            id: "tpl_browsers_eco".into(),
            process_pattern: "chrome.exe".into(),
            affinity: CoreAffinityPreset::ECoresOnly,
            priority: "Below Normal".into(),
            power_plan_guid: None,
            enabled: false,
        },
        AutomatorRule {
            id: "tpl_docker_eco".into(),
            process_pattern: "com.docker.backend.exe".into(),
            affinity: CoreAffinityPreset::ECoresOnly,
            priority: "Below Normal".into(),
            power_plan_guid: None,
            enabled: false,
        },
    ]
}

fn save_automator_rules(rules: &[AutomatorRule]) -> Result<(), String> {
    let path = rules_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(rules).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}
