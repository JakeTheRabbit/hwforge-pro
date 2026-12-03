pub mod buses;
pub mod cpu;
pub mod gpu;
pub mod monitor;
pub mod network;
pub mod smbios;
pub mod storage;
pub mod system;

use crate::hardware::gpu::NvmlBackend;
use crate::model::SystemInventory;
use chrono::Local;

pub fn discover_system_inventory(nvml: Option<&NvmlBackend>) -> SystemInventory {
    let smbios = smbios::parse_smbios();
    let cpu = cpu::collect_cpu_info(
        smbios.cpu_socket.as_deref(),
        smbios.cpu_max_mhz,
        smbios.cpu_ext_mhz,
    );
    let gpus = gpu::enumerate_gpus(nvml);
    let monitors = monitor::collect_monitors();
    let drives = storage::collect_physical_drives();
    let volumes = storage::collect_logical_volumes();
    let network_adapters = network::collect_network_adapters();
    let pci_devices = buses::collect_pci_devices();
    let usb_devices = buses::collect_usb_devices();
    let audio_devices = buses::collect_audio_devices();
    let os = system::collect_os_info();

    SystemInventory {
        computer_name: system::get_computer_name(),
        captured_at: Local::now(),
        is_elevated: system::is_process_elevated(),
        cpu,
        bios: smbios.bios,
        motherboard: smbios.motherboard,
        memory: smbios.memory,
        gpus,
        monitors,
        drives,
        volumes,
        network_adapters,
        pci_devices,
        usb_devices,
        audio_devices,
        os,
    }
}
