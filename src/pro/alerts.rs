use crate::model::{AlertCondition, AlertEvent, AlertRule, SensorReading};
use chrono::Local;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;

pub fn evaluate_alerts(
    rules: &mut [AlertRule],
    readings: &mut HashMap<String, SensorReading>,
    elapsed_secs: f64,
    event_log: &mut Vec<AlertEvent>,
) {
    // Clear active flags first
    for r in readings.values_mut() {
        r.alert_active = false;
    }

    for rule in rules.iter_mut() {
        if !rule.enabled {
            continue;
        }
        let Some(reading) = readings.get_mut(&rule.sensor_id) else {
            continue;
        };

        let triggered = match rule.condition {
            AlertCondition::GreaterThan => reading.current > rule.threshold,
            AlertCondition::LessThan => reading.current < rule.threshold,
        };

        if triggered {
            reading.alert_active = true;
            let cooldown_ok = match rule.last_triggered_epoch {
                Some(prev) => (elapsed_secs - prev) >= rule.cooldown_secs as f64,
                None => true,
            };

            if cooldown_ok {
                rule.last_triggered_epoch = Some(elapsed_secs);
                event_log.push(AlertEvent {
                    timestamp: Local::now(),
                    rule_name: rule.name.clone(),
                    sensor_label: reading.label.clone(),
                    value: reading.current,
                    unit: reading.unit.clone(),
                    threshold: rule.threshold,
                    condition: rule.condition,
                });
                if event_log.len() > 200 {
                    event_log.remove(0);
                }

                if rule.play_sound {
                    unsafe {
                        let _ = MessageBeep(MB_ICONEXCLAMATION);
                    }
                }

                if !rule.run_command.trim().is_empty() {
                    let cmd = rule
                        .run_command
                        .replace("{sensor}", &reading.label)
                        .replace("{value}", &format!("{:.2}", reading.current))
                        .replace("{threshold}", &format!("{:.2}", rule.threshold));
                    std::thread::spawn(move || {
                        const CREATE_NO_WINDOW: u32 = 0x08000000;
                        let _ = std::process::Command::new("cmd")
                            .creation_flags(CREATE_NO_WINDOW)
                            .args(["/C", &cmd])
                            .spawn();
                    });
                }
            }
        }
    }
}
