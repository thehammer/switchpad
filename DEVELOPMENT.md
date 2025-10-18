# Switchpad Development Guide

## Quick Start

### Prerequisites

- Rust 1.90.0 or later
- TESmart HDMI switch on your network

### Running Locally on macOS

```bash
# Clone the repository
cd ~/Software\ Development/Open\ Source/switchpad

# Build and run
cargo run

# Run with debug logging
RUST_LOG=debug cargo run
```

### First Run

On first run, Switchpad will:
1. Create a default `config.toml` file
2. Try to connect to the switch at `192.168.1.240:5000`
3. Start the web server on port 8080
4. Launch the GUI

### Configuration

Edit `config.toml` to customize:

```toml
[switch]
ip_address = "192.168.1.240"  # Change to your switch IP
port = 5000
model = "16x1"  # or "8x1"
polling_interval_ms = 1000

[[inputs]]
id = 1
label = "PlayStation 5"  # Customize labels
enabled = true
```

### Testing Without Hardware

If you don't have a TESmart switch available:

1. **Mock Server** (TODO): We'll add a mock TCP server for testing
2. **Skip Connection**: The GUI will still launch even if the switch connection fails
3. **Logging**: Use `RUST_LOG=debug` to see connection attempts

## Project Structure

```
switchpad/
├── src/
│   ├── main.rs              # Entry point, starts web server and GUI
│   ├── config/mod.rs        # Configuration management
│   ├── tesmart/             # TESmart protocol implementation
│   │   ├── protocol.rs      # Command/response encoding
│   │   └── client.rs        # TCP client with reconnection
│   ├── gui/mod.rs           # Slint UI integration
│   └── web/mod.rs           # Axum web server (Phase 2)
├── ui/main.slint            # Slint UI definition
└── build.rs                 # Slint compilation
```

## Phase 1 Features

✅ **Implemented:**
- Touch-friendly 4x4 input grid
- Click to switch inputs
- Active input highlighting (green)
- Automatic polling for state updates
- Connection retry with exponential backoff
- Configurable input labels

🚧 **Phase 2 (Next):**
- Web configuration interface
- Auto-discovery
- Custom images for inputs

## Troubleshooting

### Connection Failed

```
Error: Failed to connect to 192.168.1.240:5000
```

**Solutions:**
1. Verify switch IP with `ping 192.168.1.240`
2. Check port is open: `nc -zv 192.168.1.240 5000`
3. Update `config.toml` with correct IP
4. Check firewall settings

### Build Errors

```bash
# Clean build
cargo clean
cargo build
```

### Slint UI Issues

The UI is defined in `ui/main.slint`. If you modify it and get compile errors:

```bash
# Rebuild with verbose output
cargo build --verbose
```

## Running Tests

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture

# Test specific module
cargo test tesmart::protocol
```

## Code Style

```bash
# Format code
cargo fmt

# Check lints
cargo clippy
```

## Debugging

### Enable Debug Logging

```bash
RUST_LOG=switchpad=debug cargo run
```

### Log Levels

- `error` - Critical errors only
- `warn` - Warnings and errors
- `info` - General information (default)
- `debug` - Detailed debugging
- `trace` - Very verbose (includes all network traffic)

### Protocol Debugging

To see raw TCP commands:

```bash
RUST_LOG=switchpad::tesmart=trace cargo run
```

## Next Steps

1. **Test with your TESmart switch**
   - Update `config.toml` with your switch IP
   - Run `cargo run`
   - Click buttons to switch inputs

2. **Customize input labels**
   - Edit `config.toml`
   - Restart application

3. **Report issues**
   - Create GitHub issue with logs
   - Include switch model and configuration

## Contributing

See main [README.md](README.md) for contribution guidelines.
