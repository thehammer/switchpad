# Switchpad Deployment Guide

This guide covers deploying Switchpad to a Raspberry Pi with an official touchscreen.

## Prerequisites

- Raspberry Pi (3, 4, or 5 recommended)
- Official Raspberry Pi touchscreen (7" original or Touch Display 2)
- Raspberry Pi OS (64-bit recommended)
- Git and build tools installed on the Pi

## Supported Displays

Switchpad supports all official Raspberry Pi touchscreens:

| Display | Resolution | Orientation | Flag |
|---------|-----------|-------------|------|
| Original 7" Touch Display | 800×480 | Landscape | `--display original-7-inch` |
| Touch Display 2 (5" or 7") | 720×1280 | Portrait | `--display touch-display-2-portrait` |
| Touch Display 2 (5" or 7") | 1280×720 | Landscape | `--display touch-display-2-landscape` (default) |

## Quick Installation

### 1. Build on Raspberry Pi

Clone and build Switchpad on your Raspberry Pi:

```bash
# Install Rust if not already installed
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env

# Clone the repository
git clone https://github.com/yourusername/switchpad.git
cd switchpad

# Build release binary
cargo build --release
```

### 2. Configure Your Switch

Edit `config.toml` to match your TESmart switch setup:

```bash
cp config.example.toml config.toml
nano config.toml
```

Set your switch's IP address, port, and configure inputs.

### 3. Install as System Service

Run the installation script:

```bash
sudo ./deploy/install.sh
```

This will:
- Install Switchpad to `/opt/switchpad`
- Copy configuration and web UI files
- Install and enable the systemd service
- Configure automatic startup on boot

### 4. Start the Service

```bash
sudo systemctl start switchpad
```

Check status:

```bash
sudo systemctl status switchpad
```

View logs:

```bash
sudo journalctl -u switchpad -f
```

## Display Configuration

The default display preset is Touch Display 2 in landscape mode (1280×720). To use a different display:

1. Edit the service file:
```bash
sudo nano /etc/systemd/system/switchpad.service
```

2. Change the `ExecStart` line to include your display preset:
```
ExecStart=/opt/switchpad/switchpad --display original-7-inch
```

3. Reload and restart:
```bash
sudo systemctl daemon-reload
sudo systemctl restart switchpad
```

## Manual Installation

If you prefer manual installation:

1. Build the project:
```bash
cargo build --release
```

2. Copy files to installation directory:
```bash
sudo mkdir -p /opt/switchpad
sudo cp target/release/switchpad /opt/switchpad/
sudo cp config.toml /opt/switchpad/
sudo cp -r web-ui /opt/switchpad/
sudo chown -R pi:pi /opt/switchpad
```

3. Install systemd service:
```bash
sudo cp deploy/switchpad.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable switchpad
sudo systemctl start switchpad
```

## Service Management

### Start/Stop/Restart

```bash
sudo systemctl start switchpad    # Start the service
sudo systemctl stop switchpad     # Stop the service
sudo systemctl restart switchpad  # Restart the service
```

### Enable/Disable Autostart

```bash
sudo systemctl enable switchpad   # Start on boot
sudo systemctl disable switchpad  # Don't start on boot
```

### View Logs

```bash
# Follow logs in real-time
sudo journalctl -u switchpad -f

# View recent logs
sudo journalctl -u switchpad -n 100

# View logs since last boot
sudo journalctl -u switchpad -b
```

## Web Configuration Interface

Once Switchpad is running, you can access the web configuration interface:

```
http://raspberrypi.local:8080
```

Or use your Pi's IP address:

```
http://192.168.1.100:8080
```

From the web interface you can:
- Upload custom images for each input
- Change input labels
- Enable/disable inputs
- Adjust polling interval
- Enable/disable buzzer

**Note:** Changes made via the web interface take effect immediately without restarting the application (hot reload).

## Updating Switchpad

To update to a new version:

```bash
cd ~/switchpad
git pull
cargo build --release
sudo systemctl stop switchpad
sudo cp target/release/switchpad /opt/switchpad/
sudo systemctl start switchpad
```

## Troubleshooting

### Service won't start

Check the logs:
```bash
sudo journalctl -u switchpad -n 50
```

Common issues:
- Config file missing or invalid
- Switch not reachable (check IP/port in config.toml)
- Permissions issues (ensure files owned by pi user)

### GUI not displaying

- Verify display is properly connected
- Check if GUI is running: `ps aux | grep switchpad`
- Try running manually to see errors: `/opt/switchpad/switchpad`

### Can't connect to switch

- Verify switch IP address in config.toml
- Test network connectivity: `ping <switch-ip>`
- Check switch is powered on and network cable connected

### Web UI not accessible

- Verify service is running: `sudo systemctl status switchpad`
- Check port 8080 isn't blocked: `sudo netstat -tlnp | grep 8080`
- Try accessing from the Pi itself: `curl http://localhost:8080`

## Uninstalling

To completely remove Switchpad:

```bash
sudo systemctl stop switchpad
sudo systemctl disable switchpad
sudo rm /etc/systemd/system/switchpad.service
sudo systemctl daemon-reload
sudo rm -rf /opt/switchpad
```

## Advanced Configuration

### Running on Different Port

Edit the service file to pass custom port:
```bash
sudo nano /etc/systemd/system/switchpad.service
```

Add environment variable:
```
Environment="WEB_PORT=8081"
```

### Custom Log Level

Change the `RUST_LOG` environment variable in the service file:
```
Environment="RUST_LOG=debug"
```

Levels: `error`, `warn`, `info`, `debug`, `trace`

### Running Without Display (Headless)

You can run Switchpad without a display to use only the web interface. Modify the service to skip the GUI initialization (requires code changes).

## Support

For issues and questions:
- GitHub Issues: https://github.com/yourusername/switchpad/issues
- Documentation: https://github.com/yourusername/switchpad

## License

Switchpad is open source software licensed under the MIT License.
