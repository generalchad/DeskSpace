# Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Status

- **Current status:** Pending approval by SignPath Foundation.
- Until SignPath Foundation approves the project and the signing secrets are configured in GitHub Actions, official releases remain unsigned and Windows SmartScreen may display an unrecognized-publisher warning on first launch.

## What is signed

Only official tagged releases built by [`.github/workflows/release.yml`](.github/workflows/release.yml) on GitHub-hosted runners are signed:

- `deskspace.exe` and `deskspace-watchdog.exe` (distributed inside both the portable ZIP and the NSIS installer)
- `deskspace_<version>_x64-setup.exe` (the per-user NSIS installer, Authenticode-signed before minisign writes `latest.json`)

Local developer builds, pull-request builds, nightly builds, and unofficial forks are never signed.

## Source and build provenance

- **Official repository:** <https://github.com/generalchad/DeskSpace> (licensed under Apache-2.0; see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE))
- **Build system:** Release artifacts are compiled exclusively on clean GitHub-hosted runners in [`.github/workflows/release.yml`](.github/workflows/release.yml) using the toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml), `--locked` dependencies, `--remap-path-prefix`, and `/Brepro`.

## Team roles and access control

- **Maintainer, committer, reviewer, and signing approver:** Timothy W. Brown (`generalchad`)
- All maintainers and anyone granted commit, review, or signing-approval privileges must enforce multi-factor authentication (MFA) on both GitHub and SignPath.
- Production signing requests require explicit maintainer approval in SignPath before a certificate signature is applied.

## Key protection and revocation

- Private signing keys are generated, stored, and used exclusively inside SignPath-managed Hardware Security Modules (HSMs) and are never accessible to maintainers or CI runners.
- If a maintainer account, release workflow, or signed artifact is suspected of compromise, publishing is halted immediately and SignPath Foundation is notified to revoke the certificate.

## Privacy

DeskSpace collects no telemetry and stays offline except for opt-in update checks and user-confirmed icon-set downloads. See [`SECURITY.md`](SECURITY.md#privacy) for details.

## Verifying a download

1. **Portable ZIP checksum:** Verify the `.zip` archive against the published `.zip.sha256` file.
2. **Authenticode signature (once signing is active):** Right-click the executable or installer in Windows Explorer, open **Properties** > **Digital Signatures**, and confirm a valid signature issued to SignPath Foundation, or verify with PowerShell:

```powershell
Get-AuthenticodeSignature .\deskspace_<version>_x64-setup.exe | Format-List Status, SignerCertificate
```

## Reporting issues

Report security vulnerabilities, tampered artifacts, or certificate concerns privately through [`SECURITY.md`](SECURITY.md) or [GitHub Security Advisories](https://github.com/generalchad/DeskSpace/security/advisories/new).
