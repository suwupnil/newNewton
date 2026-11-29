# WinGet Setup

This directory contains the winget manifests for `suwupnil.newnewton`, ready to submit to [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs).

## Layout

```
winget/manifests/s/uw/suwupnil/newnewton/<version>/
├── suwupnil.newnewton.yaml               # version manifest
├── suwupnil.newnewton.installer.yaml     # installer manifest (portable zip)
└── suwupnil.newnewton.locale.en-US.yaml  # locale/publisher metadata
```

These paths map directly onto the `manifests/` tree in `microsoft/winget-pkgs`.

## One-Time Setup

1. **Fork `microsoft/winget-pkgs`** under your GitHub account.

2. **Create a classic PAT** at <https://github.com/settings/tokens> with scopes:
   - `public_repo`
   - `workflow` (required by winget-releaser when syncing its fork)

   Fine-grained PATs are NOT supported.

3. **Add the secret** to this repo: Settings → Secrets and variables → Actions →
   `WINGET_TOKEN` = your classic PAT.

4. **Submit the first version manually** (winget-releaser only updates packages
   that already exist in winget-pkgs):

   ```bash
   git clone https://github.com/<you>/winget-pkgs.git
   cd winget-pkgs
   mkdir -p manifests/s/uw/suwupnil/newnewton/1.4.0
   cp /path/to/newNewton/winget/manifests/s/uw/suwupnil/newnewton/1.4.0/*.yaml \
      manifests/s/uw/suwupnil/newnewton/1.4.0/
   git checkout -b newton-mcp-1.4.0
   git add manifests/s/uw/suwupnil/newnewton
   git commit -m "New package: suwupnil.newnewton version 1.4.0"
   git push -u origin newton-mcp-1.4.0
   gh pr create --repo microsoft/winget-pkgs \
     --title "New package: suwupnil.newnewton 1.4.0" \
     --body "See https://github.com/suwupnil/newNewton for details."
   ```

   Validation bots will comment on the PR; respond to any feedback and it will
   be merged by a community moderator (usually within a few days for a first
   submission).

## Automatic Updates

Once v1.4.0 is live in winget-pkgs, `.github/workflows/winget.yml` runs on every
`release: published` event and opens a version-bump PR to winget-pkgs using
[`vedantmgoyal9/winget-releaser`](https://github.com/vedantmgoyal9/winget-releaser).
It matches the Windows asset with `installers-regex: 'newnewton-mcp-v.*-windows-x86_64\.zip$'`
and computes the SHA256 automatically.

You can also trigger it manually for an existing tag:

```bash
gh workflow run winget.yml -f release-tag=v1.4.0
```

## Notes

- The v1.4.0 manifest points at `newton-mcp-server-v1.4.0-windows-x86_64.zip`
  (the only Windows asset published so far). From the next release onward the
  asset is `newnewton-mcp-v*-windows-x86_64.zip` containing `newnewton.exe`,
  `newnewton-mcp.exe`, and `newton-mcp-server.exe`.
- The package is a **portable zip** install (`InstallerType: zip`, user scope) —
  winget extracts it under `%LOCALAPPDATA%\Microsoft\WinGet\Packages` and adds
  the directory to the user PATH. No installer UI, works silently.
- `winget upgrade` / `winget uninstall` are handled entirely by winget.
