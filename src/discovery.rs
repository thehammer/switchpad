// Network discovery for TESmart switches

use std::net::IpAddr;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tracing::{debug, info};

use crate::tesmart::TesmartClient;

#[derive(Debug, Clone)]
pub struct DiscoveredSwitch {
    pub ip_address: String,
    pub model: String,
}

/// Discover TESmart switches on the local network
pub async fn discover_switches(subnet: Option<&str>) -> Vec<DiscoveredSwitch> {
    info!("Starting network discovery for TESmart switches");

    // Get the subnet to scan
    let subnet = match subnet {
        Some(s) => s.to_string(),
        None => {
            // Try to get local IP and derive subnet
            match local_ip_address::local_ip() {
                Ok(IpAddr::V4(ip)) => {
                    let octets = ip.octets();
                    format!("{}.{}.{}", octets[0], octets[1], octets[2])
                }
                _ => {
                    info!("Could not determine local IP, using default subnet 192.168.1");
                    "192.168.1".to_string()
                }
            }
        }
    };

    info!("Scanning subnet: {}.0/24", subnet);

    let mut discovered = Vec::new();
    let mut handles = Vec::new();

    // Scan all IPs in the subnet
    for i in 1..255 {
        let ip = format!("{}.{}", subnet, i);
        let handle = tokio::spawn(async move { probe_ip(ip).await });
        handles.push(handle);
    }

    // Collect results
    for handle in handles {
        if let Ok(Some(switch)) = handle.await {
            info!("Discovered switch at {}", switch.ip_address);
            discovered.push(switch);
        }
    }

    info!("Discovery complete. Found {} switch(es)", discovered.len());
    discovered
}

/// Probe a specific IP address to see if it's a TESmart switch
async fn probe_ip(ip: String) -> Option<DiscoveredSwitch> {
    let addr = format!("{}:5000", ip);

    // Try to connect with a short timeout
    let stream = match timeout(Duration::from_millis(200), TcpStream::connect(&addr)).await {
        Ok(Ok(stream)) => stream,
        _ => return None,
    };

    drop(stream); // Close the connection

    // If we can connect on port 5000, try to verify it's a TESmart switch
    let client = TesmartClient::new(&ip, 5000);

    match timeout(Duration::from_secs(1), client.connect()).await {
        Ok(Ok(_)) => {
            // Try to query the active input to confirm it's a TESmart switch
            match timeout(Duration::from_secs(1), client.get_active_input()).await {
                Ok(Ok(input)) => {
                    debug!("Verified TESmart switch at {} (active input: {})", ip, input);

                    // Determine model based on active input range
                    let model = if input <= 8 {
                        "8x1 or 16x1".to_string()
                    } else {
                        "16x1".to_string()
                    };

                    Some(DiscoveredSwitch {
                        ip_address: ip,
                        model,
                    })
                }
                _ => {
                    debug!("Port 5000 open at {} but no valid TESmart response", ip);
                    None
                }
            }
        }
        _ => None,
    }
}
