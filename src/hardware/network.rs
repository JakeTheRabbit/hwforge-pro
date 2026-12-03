use crate::model::NetworkAdapterInfo;
use std::net::{Ipv4Addr, Ipv6Addr};
use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_PREFIX, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6,
};

pub fn collect_network_adapters() -> Vec<NetworkAdapterInfo> {
    let mut out = Vec::new();
    unsafe {
        let mut size: u32 = 32 * 1024;
        let mut buf = vec![0u8; size as usize];
        let mut ret = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            GAA_FLAG_INCLUDE_PREFIX,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut size,
        );
        if ret == ERROR_BUFFER_OVERFLOW.0 {
            buf.resize(size as usize, 0);
            ret = GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                GAA_FLAG_INCLUDE_PREFIX,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut size,
            );
        }
        if ret != 0 {
            return out;
        }

        let mut curr = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !curr.is_null() {
            let a = &*curr;
            // Skip software loopback (IfType == 24)
            if a.IfType != 24 {
                let name = pwstr_to_string(a.FriendlyName.0);
                let description = pwstr_to_string(a.Description.0);
                let mac_len = (a.PhysicalAddressLength as usize).min(a.PhysicalAddress.len());
                let mac_address = a.PhysicalAddress[..mac_len]
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(":");

                let mut ipv4 = Vec::new();
                let mut ipv6 = Vec::new();
                let mut uni = a.FirstUnicastAddress;
                while !uni.is_null() {
                    let u = &*uni;
                    if !u.Address.lpSockaddr.is_null() {
                        let sa = &*u.Address.lpSockaddr;
                        if sa.sa_family == AF_INET {
                            let sin = &*(u.Address.lpSockaddr as *const SOCKADDR_IN);
                            let octets = sin.sin_addr.S_un.S_addr.to_ne_bytes();
                            ipv4.push(Ipv4Addr::from(octets).to_string());
                        } else if sa.sa_family == AF_INET6 {
                            let sin6 = &*(u.Address.lpSockaddr as *const SOCKADDR_IN6);
                            let bytes = sin6.sin6_addr.u.Byte;
                            ipv6.push(Ipv6Addr::from(bytes).to_string());
                        }
                    }
                    uni = u.Next;
                }

                let link_speed_mbps = if a.TransmitLinkSpeed == u64::MAX {
                    0
                } else {
                    a.TransmitLinkSpeed / 1_000_000
                };
                let is_up = a.OperStatus == IfOperStatusUp;
                let adapter_type = match a.IfType {
                    6 => "Ethernet",
                    71 => "Wi-Fi (802.11)",
                    131 => "Tunnel",
                    53 => "Virtual / VPN",
                    _ => "Network",
                }
                .to_string();

                out.push(NetworkAdapterInfo {
                    name,
                    description,
                    interface_luid: a.Luid.Value,
                    mac_address,
                    ipv4_addresses: ipv4,
                    ipv6_addresses: ipv6,
                    link_speed_mbps,
                    is_up,
                    adapter_type,
                });
            }
            curr = a.Next;
        }
    }
    // Sort active adapters first
    out.sort_by(|a, b| b.is_up.cmp(&a.is_up).then(b.link_speed_mbps.cmp(&a.link_speed_mbps)));
    out
}

unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 && len < 512 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
            .trim()
            .to_string()
    }
}
