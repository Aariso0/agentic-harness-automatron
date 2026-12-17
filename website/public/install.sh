#!/bin/bash
# Automatron Installer
# Downloads and installs the latest release of Automatron
# Supports: AppImage, .deb, .rpm, .flatpak, .tar.gz, .zip

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

REPO="Aariso0/agentic-harness-automatron"
API_URL="https://api.github.com/repos/${REPO}/releases/latest"

# Print colored message
print_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
print_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
print_warning() { echo -e "${YELLOW}[WARNING]${NC} $*"; }
print_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Detect OS and architecture
detect_platform() {
    OS=$(uname -s | tr '[:upper:]' '[:lower:]')
    ARCH=$(uname -m)

    case "$ARCH" in
        x86_64|amd64) ARCH="x86_64" ;;
        aarch64|arm64) ARCH="aarch64" ;;
        *) print_error "Unsupported architecture: $ARCH"; exit 1 ;;
    esac

    case "$OS" in
        linux) PLATFORM="linux" ;;
        darwin) PLATFORM="darwin" ;;
        *) print_error "Unsupported OS: $OS"; exit 1 ;;
    esac

    print_info "Detected platform: ${PLATFORM}-${ARCH}"
}

# Fetch latest release info
fetch_latest_release() {
    print_info "Fetching latest release from GitHub..."

    RELEASE_JSON=$(curl -sSL -H "Accept: application/vnd.github+json" "$API_URL" || {
        print_error "Failed to fetch release info. Check network connectivity."
        exit 1
    })

    TAG_NAME=$(echo "$RELEASE_JSON" | grep -o '"tag_name": "[^"]*' | cut -d'"' -f4 || true)
    VERSION=$(echo "$TAG_NAME" | sed 's/^v//' || true)

    if [ -z "$TAG_NAME" ]; then
        print_error "Could not determine latest release version."
        exit 1
    fi

    print_info "Latest version: $TAG_NAME"
}

# Select best asset for current platform
select_asset() {
    ASSETS=$(echo "$RELEASE_JSON" | grep -o '"browser_download_url": "[^"]*' | cut -d'"' -f4 || true)

    # Priority order for Linux
    if [ "$PLATFORM" = "linux" ]; then
        # 1. AppImage (universal, no dependencies)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.AppImage$" | head -1)
        if [ -n "$ASSET_URL" ]; then
            ASSET_TYPE="appimage"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 2. .deb (Debian/Ubuntu)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.deb$" | head -1)
        if [ -n "$ASSET_URL" ] && command -v dpkg >/dev/null 2>&1; then
            ASSET_TYPE="deb"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 3. .rpm (Fedora/RHEL)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.rpm$" | head -1)
        if [ -n "$ASSET_URL" ] && command -v rpm >/dev/null 2>&1; then
            ASSET_TYPE="rpm"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 4. .flatpak (Flatpak)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.flatpak$" | head -1)
        if [ -n "$ASSET_URL" ] && command -v flatpak >/dev/null 2>&1; then
            ASSET_TYPE="flatpak"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 5. .tar.gz (generic Linux)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.tar\.gz$" | head -1)
        if [ -n "$ASSET_URL" ]; then
            ASSET_TYPE="tarball"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 6. .zip (generic)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.zip$" | head -1 || true)
        if [ -n "$ASSET_URL" ]; then
            ASSET_TYPE="zip"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi
    fi

    # Priority order for macOS
    if [ "$PLATFORM" = "darwin" ]; then
        # 1. .dmg (macOS disk image)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.dmg$" | head -1 || true)
        if [ -n "$ASSET_URL" ]; then
            ASSET_TYPE="dmg"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 2. .tar.gz (generic macOS)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.tar\.gz$" | head -1 || true)
        if [ -n "$ASSET_URL" ]; then
            ASSET_TYPE="tarball"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi

        # 3. .zip (generic macOS)
        ASSET_URL=$(echo "$ASSETS" | grep -i "\.zip$" | head -1 || true)
        if [ -n "$ASSET_URL" ]; then
            ASSET_TYPE="zip"
            FILENAME=$(basename "$ASSET_URL")
            return 0
        fi
    fi

    print_error "No suitable asset found for ${PLATFORM}-${ARCH}"
    print_info "Available assets:"
    echo "$ASSETS" | sed 's/^/  /'
    exit 1
}

# Create temporary directory for this installation session
TMP_DIR=$(mktemp -d)
trap "rm -rf $TMP_DIR" EXIT

download_asset() {
    print_info "Downloading $FILENAME..."
    curl -sSL -o "$TMP_DIR/$FILENAME" "$ASSET_URL" || {
        print_error "Failed to download $FILENAME"
        exit 1
    }
    print_success "Downloaded to $TMP_DIR/$FILENAME"
}

# Install based on asset type
install_asset() {
    case "$ASSET_TYPE" in
        appimage)
            install_appimage
            ;;
        deb)
            install_deb
            ;;
        rpm)
            install_rpm
            ;;
        flatpak)
            install_flatpak
            ;;
        tarball)
            install_tarball
            ;;
        zip)
            install_zip
            ;;
        dmg)
            install_dmg
            ;;
        *)
            print_error "Unknown asset type: $ASSET_TYPE"
            exit 1
            ;;
    esac
}

install_appimage() {
    print_info "Installing AppImage..."
    chmod +x "$TMP_DIR/$FILENAME"

    # Move to user's local bin
    INSTALL_DIR="$HOME/.local/bin"
    mkdir -p "$INSTALL_DIR"
    mv "$TMP_DIR/$FILENAME" "$INSTALL_DIR/automatron"

    # Add to PATH if not already
    if [[ ":$PATH:" != *":$INSTALL_DIR:"* ]]; then
        print_warning "Add $INSTALL_DIR to your PATH to run automatron:"
        print_warning "  export PATH=\"\$PATH:$INSTALL_DIR\""
        # Try to add to shell config
        for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
            if [ -f "$rc" ] && ! grep -q "$INSTALL_DIR" "$rc"; then
                echo "export PATH=\"\$PATH:$INSTALL_DIR\"" >> "$rc"
                print_info "Added $INSTALL_DIR to PATH in $rc"
                break
            fi
        done
    fi

    print_success "Installed AppImage to $INSTALL_DIR/automatron"
}

install_deb() {
    print_info "Installing .deb package (requires sudo)..."
    sudo dpkg -i "$TMP_DIR/$FILENAME" || {
        print_warning "dpkg failed, trying to fix dependencies..."
        sudo apt-get install -f -y
        sudo dpkg -i "$TMP_DIR/$FILENAME"
    }
    print_success "Installed .deb package"
}

install_rpm() {
    print_info "Installing .rpm package (requires sudo)..."
    sudo rpm -i "$TMP_DIR/$FILENAME" || {
        print_warning "rpm failed, trying with dnf..."
        sudo dnf install -y "$TMP_DIR/$FILENAME" || sudo yum install -y "$TMP_DIR/$FILENAME"
    }
    print_success "Installed .rpm package"
}

install_flatpak() {
    print_info "Installing Flatpak..."
    flatpak install --user -y "$TMP_DIR/$FILENAME"
    print_success "Installed Flatpak"
}

install_tarball() {
    print_info "Extracting tarball..."
    tar -xzf "$TMP_DIR/$FILENAME" -C "$TMP_DIR/"

    # Find the binary
    BINARY=$(find "$TMP_DIR" -name "automatron" -type f -executable 2>/dev/null | head -1)
    if [ -z "$BINARY" ]; then
        BINARY=$(find "$TMP_DIR" -name "automatron-harness" -type f -executable 2>/dev/null | head -1)
    fi

    if [ -z "$BINARY" ]; then
        print_error "Could not find executable in tarball"
        exit 1
    fi

    INSTALL_DIR="$HOME/.local/bin"
    mkdir -p "$INSTALL_DIR"
    cp "$BINARY" "$INSTALL_DIR/automatron"
    chmod +x "$INSTALL_DIR/automatron"

    if [[ ":$PATH:" != *":$INSTALL_DIR:"* ]]; then
        print_warning "Add $INSTALL_DIR to your PATH to run automatron:"
        print_warning "  export PATH=\"\$PATH:$INSTALL_DIR\""
    fi

    print_success "Installed from tarball to $INSTALL_DIR/automatron"
}

install_zip() {
    print_info "Extracting zip..."
    unzip -q "$TMP_DIR/$FILENAME" -d "$TMP_DIR/"

    # Find the binary
    BINARY=$(find "$TMP_DIR" -name "automatron" -type f -executable 2>/dev/null | head -1)
    if [ -z "$BINARY" ]; then
        BINARY=$(find "$TMP_DIR" -name "automatron-harness" -type f -executable 2>/dev/null | head -1)
    fi

    if [ -z "$BINARY" ]; then
        print_error "Could not find executable in zip"
        exit 1
    fi

    INSTALL_DIR="$HOME/.local/bin"
    mkdir -p "$INSTALL_DIR"
    cp "$BINARY" "$INSTALL_DIR/automatron"
    chmod +x "$INSTALL_DIR/automatron"

    if [[ ":$PATH:" != *":$INSTALL_DIR:"* ]]; then
        print_warning "Add $INSTALL_DIR to your PATH to run automatron:"
        print_warning "  export PATH=\"\$PATH:$INSTALL_DIR\""
    fi

    print_success "Installed from zip to $INSTALL_DIR/automatron"
}

install_dmg() {
    print_info "Installing macOS disk image..."
    # DMG files typically mount and contain an App or symlink
    # For now, extract the compressed payload and copy binary
    # This is a basic implementation; real DMG handling may require hdiutil

    # Check if hdiutil is available
    if command -v hdiutil >/dev/null 2>&1; then
        # Mount the DMG
        MOUNT_PATH=$(hdiutil attach -nobrowse -plist "$TMP_DIR/$FILENAME" 2>/dev/null |
          grep -o '<key>.*</key>' | sed 's/<[^>]*>//g' | grep -i "/Volumes" | head -1)
        if [ -n "$MOUNT_PATH" ]; then
            # Find the binary in the mounted volume
            BINARY=$(find "$MOUNT_PATH" -name "automatron" -type f -executable 2>/dev/null | head -1)
            if [ -z "$BINARY" ]; then
                BINARY=$(find "$MOUNT_PATH" -name "automatron-harness" -type f -executable 2>/dev/null | head -1)
            fi
            hdiutil detach "$MOUNT_PATH" 2>/dev/null
        fi
    fi

    # Fallback: just try to extract if it's a flat zip containing a binary
    if [ -z "$BINARY" ]; then
        BINARY=$(find "$TMP_DIR" -name "automatron" -type f -executable 2>/dev/null | head -1)
        if [ -z "$BINARY" ]; then
            BINARY=$(find "$TMP_DIR" -name "automatron-harness" -type f -executable 2>/dev/null | head -1)
        fi
    fi

    if [ -z "$BINARY" ]; then
        print_error "Could not find executable in DMG or extracted content"
        exit 1
    fi

    INSTALL_DIR="$HOME/.local/bin"
    mkdir -p "$INSTALL_DIR"
    cp "$BINARY" "$INSTALL_DIR/automatron"
    chmod +x "$INSTALL_DIR/automatron"

    print_success "Installed from DMG to $INSTALL_DIR/automatron"
}

# Verify installation
verify_installation() {
    print_info "Verifying installation..."
    if command -v automatron >/dev/null 2>&1; then
        automatron --version || automatron --help 2>/dev/null || true
        print_success "Automatron is installed and in PATH"
    elif [ -f "$HOME/.local/bin/automatron" ]; then
        "$HOME/.local/bin/automatron" --version || "$HOME/.local/bin/automatron" --help 2>/dev/null || true
        print_success "Automatron installed at $HOME/.local/bin/automatron"
        print_warning "Run: export PATH=\"\$PATH:$HOME/.local/bin\" to use it"
    else
        print_warning "Could not verify installation. Try running 'automatron --help' manually."
    fi
}

# Check dependencies
check_dependencies() {
    print_info "Checking dependencies..."

    # Check for curl
    if ! command -v curl >/dev/null 2>&1; then
        print_error "curl is required but not installed."
        print_info "Install curl: sudo apt-get install curl (Debian/Ubuntu) or sudo dnf install curl (Fedora)"
        exit 1
    fi

    # Check for required tools based on asset type
    case "$ASSET_TYPE" in
        deb)
            if ! command -v dpkg >/dev/null 2>&1; then
                print_error "dpkg not found. This installer requires a Debian-based system for .deb packages."
                exit 1
            fi
            ;;
        rpm)
            if ! command -v rpm >/dev/null 2>&1; then
                print_error "rpm not found. This installer requires an RPM-based system for .rpm packages."
                exit 1
            fi
            ;;
        flatpak)
            if ! command -v flatpak >/dev/null 2>&1; then
                print_error "flatpak not found. Install flatpak to use Flatpak packages."
                exit 1
            fi
            ;;
    esac
}

# Main installation flow
main() {
    echo "========================================"
    echo "  Automatron Installer v1.0"
    echo "  Secure Desktop Layer for AI Agents"
    echo "========================================"
    echo ""

    detect_platform
    fetch_latest_release
    select_asset
    check_dependencies
    download_asset
    install_asset
    verify_installation

    echo ""
    print_success "Installation complete!"
    echo ""
    echo "Next steps:"
    echo "  1. Ensure ~/.local/bin is in your PATH"
    echo "  2. Run 'automatron --help' to get started"
    echo "  3. Read the docs: https://github.com/${REPO}#readme"
    echo ""
    print_info "The agent requires AUTOMATRON_OPERATOR_PASSWORD environment variable to be set."
    print_info "Example: export AUTOMATRON_OPERATOR_PASSWORD='your-secure-password'"
}

# Run main
main "$@"