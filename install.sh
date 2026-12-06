#!/bin/bash
set -euo pipefail

repo=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
cd "$repo"

name=agentography
# Preserve the installed app's OS identity and installer lock across the rename.
id=io.github.wiktorlazarski.engineering-agents-marketplace
executable=$name
platform=$(uname -s)

fail() {
    printf '%s\n' "$*" >&2
    exit 1
}

case "$platform" in
    Darwin)
        if [[ -n ${EAM_INSTALL_APPLICATIONS_DIR:-} ]]; then
            directory=$EAM_INSTALL_APPLICATIONS_DIR
        elif [[ -w /Applications ]]; then
            directory=/Applications
        else
            directory=$HOME/Applications
        fi
        destination=$directory/$name.app
        ;;
    Linux)
        directory=${XDG_DATA_HOME:-$HOME/.local/share}
        case "$directory" in
            *[[:cntrl:]]*|*=*) fail "The application directory cannot contain control characters or an equals sign." ;;
        esac
        destination=$directory/$id
        shortcut=$directory/applications/$id.desktop
        ;;
    *) fail "Use this installer on macOS or Linux. Windows uses install.ps1." ;;
esac
[[ "$directory" = /* ]] || fail "The application directory must be an absolute path."

is_app_bundle() {
    local bundle=$1 plist=$1/Contents/Info.plist
    [[ -d "$bundle" && ! -L "$bundle" && ! -L "$bundle/Contents" && -f "$plist" && ! -L "$plist" ]] &&
        [[ $(plutil -extract CFBundleIdentifier raw -o - -- "$plist" 2>/dev/null) = "$id" ]]
}

check_destination() {
    if [[ -e "$destination" || -L "$destination" ]]; then
        [[ -d "$destination" && ! -L "$destination" ]] ||
            fail "Installation path is already occupied: $destination"
        if [[ "$platform" = Darwin ]]; then
            is_app_bundle "$destination" || fail "Found an unrelated application at $destination"
        else
            [[ -f "$destination/.app-id" && ! -L "$destination/.app-id" ]] &&
                [[ $(cat -- "$destination/.app-id" 2>/dev/null) = "$id" ]] ||
                fail "Found an unrelated application at $destination"
        fi
    fi
    if [[ "$platform" = Linux && ( -e "$shortcut" || -L "$shortcut" ) ]]; then
        if [[ ! -f "$shortcut" || -L "$shortcut" ]] || ! grep -Fxq "X-Marketplace-Id=$id" "$shortcut"; then
            fail "Found an unrelated application shortcut at $shortcut"
        fi
    fi
}

check_destination
build=
stage=
lock=
published=0
committed=0
previous_destination=$destination

cleanup() {
    local result=$?
    trap - EXIT
    if [[ -n "$stage" ]]; then
        if [[ "$committed" = 0 ]]; then
            if [[ "$published" = 1 ]]; then
                mv -- "$destination" "$stage/incoming" || result=1
            fi
            if [[ -d "$stage/previous" ]]; then
                if [[ -e "$previous_destination" || -L "$previous_destination" ]] ||
                    ! mv -- "$stage/previous" "$previous_destination"; then
                    printf 'Previous installation remains at %s\n' "$stage/previous" >&2
                    stage=
                    result=1
                fi
            fi
        fi
        if [[ -n "$stage" ]] && ! rm -rf -- "$stage"; then
            printf 'Installer files remain at %s\n' "$stage" >&2
            result=1
        fi
    fi
    if [[ -n "$build" ]] && ! rm -rf -- "$build"; then
        printf 'Build files remain at %s\n' "$build" >&2
        result=1
    fi
    if [[ -n "$lock" ]] && ! rmdir -- "$lock"; then
        printf 'Installer lock remains at %s\n' "$lock" >&2
        result=1
    fi
    exit "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

binary=${EAM_INSTALL_BINARY:-}
if [[ -z "$binary" ]]; then
    command -v cargo >/dev/null || fail "Install Rust with rustup before running this installer."
    build=$(mktemp -d "${TMPDIR:-/tmp}/eam-build.XXXXXX")
    printf 'Building %s\n' "$name"
    cargo install --path . --bin "$executable" --locked --no-track --quiet --root "$build"
    binary=$build/bin/$executable
fi
[[ -f "$binary" && -x "$binary" ]] || fail "The desktop executable was not found at $binary"

mkdir -p -- "$directory"
lock_path=$directory/.$id.install-lock
mkdir -- "$lock_path" || fail "Another installer is using $directory"
lock=$lock_path
check_destination
stage=$(mktemp -d "$directory/.eam-install.XXXXXX")
if [[ "$platform" = Darwin ]]; then
    incoming=$stage/staged.app
    resources=$incoming/Contents/Resources
    mkdir -p -- "$incoming/Contents/MacOS" "$resources"
    install -m 755 -- "$binary" "$incoming/Contents/MacOS/$executable"
    install -m 644 -- "$repo/assets/app-icon.icns" "$resources/AppIcon.icns"
    version=$(sed -n 's/^version = "\([0-9][0-9.]*\)[^"]*"/\1/p' Cargo.toml | head -n 1)
    [[ -n "$version" ]] || fail "Could not read the app version from Cargo.toml."
    cat > "$incoming/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key><string>$name</string>
    <key>CFBundleName</key><string>$name</string>
    <key>CFBundleIdentifier</key><string>$id</string>
    <key>CFBundleExecutable</key><string>$executable</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>CFBundleIconFile</key><string>AppIcon.icns</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
    codesign --force --sign - --timestamp=none "$incoming"
    codesign --verify --strict "$incoming"
else
    incoming=$stage/incoming
    mkdir -p -- "$incoming" "$directory/applications"
    install -m 755 -- "$binary" "$incoming/$executable"
    install -m 644 -- "$repo/assets/app-icon.svg" "$incoming/icon.svg"
    printf '%s\n' "$id" > "$incoming/.app-id"
    exec_path=$(printf '%s' "$destination/$executable" | sed 's/[\\"`$]/\\&/g; s/%/%%/g; s/\\/\\\\/g')
    icon_path=$(printf '%s' "$destination/icon.svg" | sed 's/\\/\\\\/g')
    cat > "$stage/shortcut" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$name
Comment=Browse and install project components
Exec="$exec_path"
Icon=$icon_path
Terminal=false
Categories=Development;
X-Marketplace-Id=$id
DESKTOP
fi

if [[ -d "$destination" ]]; then
    if [[ "$platform" = Darwin ]]; then
        # A case-insensitive volume may have resolved the former spelling.
        for existing in "$directory"/[Aa]gentography.app; do
            if [[ ! -L "$existing" && "$existing" -ef "$destination" ]]; then
                previous_destination=$existing
                break
            fi
        done
    fi
    mv -- "$destination" "$stage/previous"
fi
mv -- "$incoming" "$destination"
published=1
if [[ "$platform" = Linux ]]; then
    mv -f -- "$stage/shortcut" "$shortcut"
fi
committed=1

if [[ "$platform" = Darwin ]]; then
    for legacy_name in 'Agentography' 'Agent Part Picker' 'Engineering Agents Marketplace'; do
        legacy="$directory/$legacy_name.app"
        if [[ ! "$legacy" -ef "$destination" ]] && is_app_bundle "$legacy"; then
            mv -- "$legacy" "$stage/$legacy_name.app" ||
                printf 'Could not retire %s. Close it and rerun install.sh.\n' "$legacy" >&2
        fi
    done
    register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
    if [[ -x "$register" && ${EAM_INSTALL_SKIP_REGISTRATION:-0} != 1 ]]; then
        "$register" -f "$destination" || printf 'Open the installed app once to register it with Launch Services.\n' >&2
    fi
fi
printf 'Installed %s\n' "$destination"
