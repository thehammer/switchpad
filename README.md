# Switchpad

A touch-screen GUI application for controlling TESmart HDMI switches, designed for Raspberry Pi deployment.

## Features

- 🎮 **Touch-friendly interface** - Control your HDMI switch with a simple tap
- 🖼️ **Custom input images** - Add custom images for each input (e.g., PlayStation, Xbox, Apple TV logos)
- 🌐 **Web configuration** - Configure everything through a web browser on your local network
- 🔍 **Auto-discovery** - Automatically find TESmart switches on your network
- 🔄 **Real-time state** - Displays currently active input
- 📱 **Raspberry Pi optimized** - Built for Raspberry Pi with touchscreen
- 💻 **Cross-platform development** - Develop and test on macOS/Linux before deploying

## Hardware Requirements

- Raspberry Pi (3B+ or newer recommended)
- Official Raspberry Pi Touchscreen or compatible touch display
- TESmart HDMI/KVM switch with network connectivity
- MicroSD card (8GB minimum)

## Supported Switches

**Tested:**
- TESmart HSW1601A1U (16x1 HDMI Switch)

**Expected to work:**
- TESmart 8x1 HDMI Switches
- Other TESmart switches using TCP protocol on port 5000

## Installation

### Pre-built Image (Recommended)

Coming soon - ready-to-flash Raspberry Pi image with Switchpad pre-installed.

### Manual Installation

#### On Raspberry Pi

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Clone repository
git clone https://github.com/thehammer/switchpad.git
cd switchpad

# Build release version
cargo build --release

# Run
./target/release/switchpad
```

#### Development on macOS/Linux

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Clone and run
git clone https://github.com/thehammer/switchpad.git
cd switchpad
cargo run
```

## Configuration

On first run, Switchpad creates a default `config.toml` file. You can edit this manually or use the web interface.

### Web Interface

1. Start Switchpad
2. Open a web browser on your local network
3. Navigate to `http://<raspberry-pi-ip>:8080`
4. Configure your switch and inputs

### Example config.toml

```toml
[switch]
ip_address = "192.168.1.240"
port = 5000
model = "16x1"
polling_interval_ms = 1000

[display]
brightness = 100
timeout_seconds = 300

[[inputs]]
id = 1
label = "PlayStation 5"
enabled = true
image_path = "images/ps5.png"

[[inputs]]
id = 2
label = "Apple TV"
enabled = true
image_path = "images/appletv.png"
```

## Usage

### Touch Interface

Simply tap the input you want to switch to. The currently active input will be highlighted.

### Web Configuration

Access `http://<device-ip>:8080` to:
- Set TESmart switch IP address
- Configure input labels
- Upload custom images for each input
- Adjust display settings
- Enable/disable auto-discovery

## Development

### Project Structure

```
switchpad/
├── src/
│   ├── main.rs           # Application entry point
│   ├── gui/              # Slint-based touch interface
│   ├── web/              # Axum web server for configuration
│   ├── tesmart/          # TESmart protocol implementation
│   └── config/           # Configuration management
├── assets/               # Default images and icons
└── web-ui/               # Web interface frontend
```

### Building

```bash
# Development build
cargo build

# Release build (optimized)
cargo build --release

# Run tests
cargo test

# Run with logging
RUST_LOG=debug cargo run
```

### Cross-compiling for Raspberry Pi

```bash
# Install cross-compilation tools
cargo install cross

# Build for ARM (Raspberry Pi)
cross build --release --target armv7-unknown-linux-gnueabihf
```

## Roadmap

- [x] Phase 1: Basic GUI with TESmart switching
- [ ] Phase 2: Web configuration interface
- [ ] Phase 3: Custom image support
- [ ] Ready-to-flash Raspberry Pi image
- [ ] Auto-discovery for multiple switches
- [ ] Support for additional switch brands

## Contributing

Contributions are welcome! Please:

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests if applicable
5. Submit a pull request

## License

This project is dual-licensed:

- **GPL-3.0** for open-source use
- **Commercial license** available for commercial/closed-source applications

See [LICENSE](LICENSE) file for details.

## Support

- **Issues**: [GitHub Issues](https://github.com/thehammer/switchpad/issues)
- **Discussions**: [GitHub Discussions](https://github.com/thehammer/switchpad/discussions)

## Acknowledgments

- Built with [Slint](https://slint.dev/) for the GUI
- Inspired by the [homebridge-tesmart](https://github.com/thehammer/homebridge-tesmart) project
- Thanks to TESmart for their HDMI switches and protocol documentation

---

**Made with ❤️ for the home automation community**
