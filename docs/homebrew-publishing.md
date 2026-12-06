# Publish the macOS app with Homebrew

The macOS install available from this checkout is `./install.sh`. Cargo currently declares version `0.1.0`, and CI builds one macOS host binary and checks its ad hoc signature and icon. There is no release workflow or cask in this checkout. [Installer](../install.sh) · [Package manifest](../Cargo.toml) · [Desktop CI](../.github/workflows/ci.yml)

For the first public release, ship **one universal ZIP and one third-party cask**. Use the proposed public repository `wiktorlazarski/homebrew-tap` for both. Its GitHub Releases can serve the binary while the source repository keeps its current visibility. Anonymous requests for the source repository and proposed tap returned 404 during planning. Check that the tap name is available and that the owner can publish it. A public install needs both the tap and asset to be readable while signed out. [Homebrew tap guide](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap)

## 1. Build and qualify both architectures

Tag a reviewed source commit `vX.Y.Z` matching Cargo's version. Build with the pinned Rust 1.94.1 toolchain, committed lockfile and default desktop feature. Run `cargo build --release --locked --target <triple>` for each of `aarch64-apple-darwin` and `x86_64-apple-darwin`. Record the source commit, Xcode/SDK version and deployment target with the release.

The checkout declares no macOS minimum. Start qualification on macOS 15, which has native GitHub runners for both architectures (`macos-15` and `macos-15-intel`). Set `MACOSX_DEPLOYMENT_TARGET=15.0` for **both** builds, inspect each executable's `minos` with `xcrun vtool -show-build`, and launch the final app on both native runners at that OS major version. Record the OS patch versions exercised. If a dependency needs a newer OS, raise the target and repeat qualification before setting the cask minimum. Homebrew currently classifies Intel macOS as Tier 3. Offer the same ZIP directly to Intel users once the native app passes. [Runner architectures](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) · [Rust macOS targets](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html) · [Homebrew support tiers](https://docs.brew.sh/Support-Tiers)

Combine the executables with `lipo -create` and check the output with `lipo -verify_arch arm64 x86_64 "$binary"`. Pass its absolute path as `EAM_INSTALL_BINARY` and an empty staging directory as `EAM_INSTALL_APPLICATIONS_DIR` to `./install.sh`. This produces `Engineering Agents Marketplace.app` with bundle ID `io.github.wiktorlazarski.engineering-agents-marketplace`, executable `Contents/MacOS/engineering-agents-marketplace` and icon `Contents/Resources/Marketplace.icns`. Before signing, set `LSMinimumSystemVersion` to the release target and include the app's MIT license, catalog notices, bundled font licenses and required dependency notices in Resources. [Apple universal binaries](https://developer.apple.com/documentation/apple-silicon/building-a-universal-macos-binary) · [Catalog notices](../catalog/UPSTREAM-LICENSES.md) · [Font licenses](../src/ui/fonts/)

## 2. Sign, notarize and freeze the ZIP

The staging installer uses `codesign --sign - --timestamp=none` for local builds. For public distribution, the release owner needs an Apple Developer Program team, a **Developer ID Application** signing identity with its private key, and credentials accepted by Apple's notary service. The Account Holder can issue the certificate. Keep signing and notarization credentials in a release-only keychain or protected environment. Ordinary PR builds need only read access. [Developer ID certificates](https://developer.apple.com/help/account/certificates/create-developer-id-certificates) · [Apple notarization requirements](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

With `app` set to the absolute path of the finished bundle, `identity` to the signing identity, `profile` to the notary keychain profile, and `version` to the Cargo version, run these steps in an empty release directory.

```bash
codesign --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ditto -c -k --keepParent "$app" submission.zip
xcrun notarytool submit submission.zip --keychain-profile "$profile" --wait
```

Require an **Accepted** result and save the submission ID. On failure, inspect `xcrun notarytool log` for that submission and stop publication. Staple the ticket to the app, validate it, and create the final archive. [Apple's notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow)

```bash
xcrun stapler staple "$app"
xcrun stapler validate "$app"
archive="engineering-agents-marketplace-${version}-macos-universal.zip"
ditto -c -k --keepParent "$app" "$archive"
shasum -a 256 "$archive" > SHA256SUMS
```

Use those exact ZIP bytes for every test and upload. Re-signing, stapling or repacking can change the digest. Put the ZIP and `SHA256SUMS` in a draft release of the public tap tagged `vX.Y.Z`. Record the source tag and commit in its notes so the distribution tag can be traced to the source build. Enable GitHub release immutability before publishing. [Immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)

## 3. Test the cask before announcing it

Prepare `Casks/engineering-agents-marketplace.rb` in the tap. This example assumes a first release of `0.1.0` qualified on macOS 15. Substitute the actual version, final SHA-256 and verified minimum in the release PR. The `app` stanza installs the bundle without running a checkout installer or touching projects. [Cask Cookbook](https://docs.brew.sh/Cask-Cookbook)

```ruby
cask "engineering-agents-marketplace" do
  version "0.1.0"
  sha256 "<64 hex digits from SHA256SUMS>"

  url "https://github.com/wiktorlazarski/homebrew-tap/releases/download/v#{version}/engineering-agents-marketplace-#{version}-macos-universal.zip"
  name "Engineering Agents Marketplace"
  desc "Desktop catalog for Codex and Claude Code project components"
  homepage "https://github.com/wiktorlazarski/homebrew-tap"

  depends_on macos: :sequoia

  app "Engineering Agents Marketplace.app"
end
```

1. On clean native Intel and Apple Silicon runners, tap the local candidate checkout with `brew tap wiktorlazarski/tap "$PWD"` from its root. Set `cask=wiktorlazarski/tap/engineering-agents-marketplace`, then run `brew trust --cask "$cask"` and `brew style --cask "$cask"`. Copy the final ZIP to the path printed by `brew --cache --cask "$cask"`, creating its parent directory first. This exercises the real cask and checksum while the release is a draft. [Homebrew manual](https://docs.brew.sh/Manpage) · [Tap trust](https://docs.brew.sh/Tap-Trust)
2. Install with `brew install --cask --appdir="$RUNNER_TEMP/Applications" "$cask"`. Check the installed bundle ID, version, icon and both Mach-O slices. Run `codesign --verify --deep --strict`, `xcrun stapler validate` and `spctl --assess --type execute --verbose=4` against the installed bundle. Launch it normally, confirm the catalog opens, quit and run `brew uninstall --cask "$cask"`. Verify removal. A failed check holds the release. [Apple distribution testing](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)
3. After both machines pass, publish the immutable release. From a clean machine, download the ZIP without credentials and run `shasum -a 256 -c SHA256SUMS` against the checksum file from that release. Run `brew audit --cask --online "$cask"` on the tap PR and repeat the install smoke test with an empty download cache to exercise the real URL. Merge the reviewed cask. Verify the fully qualified install from a fresh Homebrew installation before adding it to the README.

For the first release, a maintainer with write access to the public tap can publish the draft and open the cask PR. Keep source CI read-only. If publishing later moves to Actions, grant `contents: write` only to the release job in the distribution repository. Publishing from another repository needs a separately scoped identity, such as a GitHub App installed on the tap. [GitHub token scope](https://docs.github.com/en/actions/concepts/security/github_token)

## 4. Install, upgrade and recover

**After publication**, the user command will be `brew install --cask wiktorlazarski/tap/engineering-agents-marketplace`. If a checkout install already occupies the destination, quit it, verify its bundle ID and move that app aside before installing. Users with an unwritable system Applications folder can add `--appdir="$HOME/Applications"`. [Homebrew installation](https://docs.brew.sh/Installation)

For each update, publish a new versioned ZIP and reviewed cask change, then test upgrading from the previous release. Users run `brew update` followed by `brew upgrade --cask wiktorlazarski/tap/engineering-agents-marketplace`. If a release is broken, revert the cask to the last verified version and digest. Affected users can then run `brew update` and `brew reinstall --cask wiktorlazarski/tap/engineering-agents-marketplace`. For a broken first release, disable the cask until a corrected version passes. Keep published asset bytes and version tags immutable.
