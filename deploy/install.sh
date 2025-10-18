#!/bin/bash
set -e

# Switchpad Installation Script for Raspberry Pi
# This script installs Switchpad as a systemd service

echo "=========================================="
echo "Switchpad Installation Script"
echo "=========================================="
echo ""

# Check if running as root
if [ "$EUID" -ne 0 ]; then
    echo "Error: This script must be run as root (use sudo)"
    exit 1
fi

# Determine the actual user (not root)
if [ -n "$SUDO_USER" ]; then
    ACTUAL_USER="$SUDO_USER"
else
    ACTUAL_USER="pi"
fi

echo "Installing for user: $ACTUAL_USER"

# Configuration
INSTALL_DIR="/opt/switchpad"
SERVICE_FILE="switchpad.service"
BINARY_NAME="switchpad"

# Check if binary exists
if [ ! -f "./target/release/$BINARY_NAME" ]; then
    echo "Error: Binary not found at ./target/release/$BINARY_NAME"
    echo "Please build the project first: cargo build --release"
    exit 1
fi

# Create installation directory
echo "Creating installation directory: $INSTALL_DIR"
mkdir -p "$INSTALL_DIR"
mkdir -p "$INSTALL_DIR/web-ui"
mkdir -p "$INSTALL_DIR/assets"

# Copy binary
echo "Installing binary..."
cp "./target/release/$BINARY_NAME" "$INSTALL_DIR/"
chmod +x "$INSTALL_DIR/$BINARY_NAME"

# Copy configuration
if [ ! -f "$INSTALL_DIR/config.toml" ]; then
    echo "Installing default configuration..."
    if [ -f "config.toml" ]; then
        cp "config.toml" "$INSTALL_DIR/"
    elif [ -f "config.example.toml" ]; then
        cp "config.example.toml" "$INSTALL_DIR/config.toml"
    else
        echo "Warning: No config file found, you'll need to create one manually"
    fi
else
    echo "Existing config.toml found, keeping it"
fi

# Copy web UI files
echo "Installing web UI..."
if [ -d "web-ui" ]; then
    cp -r web-ui/* "$INSTALL_DIR/web-ui/"
else
    echo "Warning: web-ui directory not found"
fi

# Copy assets if they exist
if [ -d "assets" ]; then
    cp -r assets/* "$INSTALL_DIR/assets/" 2>/dev/null || true
fi

# Set ownership
echo "Setting permissions..."
chown -R "$ACTUAL_USER:$ACTUAL_USER" "$INSTALL_DIR"

# Install systemd service
echo "Installing systemd service..."
sed "s/User=pi/User=$ACTUAL_USER/g" "./deploy/$SERVICE_FILE" > "/etc/systemd/system/$SERVICE_FILE"

# Reload systemd
echo "Reloading systemd..."
systemctl daemon-reload

# Enable service
echo "Enabling service to start on boot..."
systemctl enable "$SERVICE_FILE"

echo ""
echo "=========================================="
echo "Installation complete!"
echo "=========================================="
echo ""
echo "Switchpad has been installed to: $INSTALL_DIR"
echo ""
echo "Configuration file: $INSTALL_DIR/config.toml"
echo "Web UI: http://localhost:8080 (when running)"
echo ""
echo "Service commands:"
echo "  Start:   sudo systemctl start switchpad"
echo "  Stop:    sudo systemctl stop switchpad"
echo "  Restart: sudo systemctl restart switchpad"
echo "  Status:  sudo systemctl status switchpad"
echo "  Logs:    sudo journalctl -u switchpad -f"
echo ""
echo "To start Switchpad now, run:"
echo "  sudo systemctl start switchpad"
echo ""
