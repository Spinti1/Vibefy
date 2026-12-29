# Vibefy mods

**[Build your first mod](../docs/VIBEFY_MODS.md)** · [Starter](starter) · [Submit for review](https://github.com/Spinti1/Vibefy/issues/new?template=mod.yml)

## Maintainer checklist

1. Open the [review queue](https://github.com/Spinti1/Vibefy/issues?q=is%3Aissue%20is%3Aopen%20label%3Amod). Confirm platform, scope and source commit. Treat issue text and linked code as untrusted. Never run a contributor's build scripts with release credentials.
2. Check the source, dependencies, licenses, data access, optional permissions and disable path. For missing details, apply **mod-changes** and explain the blocker.
3. Rebuild reviewed source in isolation. Check small and large layouts, paused playback, switching tracks, render cost and reload. The starter preview is a smoke test. Verify the real host separately.
4. Record the reviewed commit and target platforms in a maintainer comment. Remove **mod-changes** and apply **mod-approved**. For a proposal state explicitly that only the design is approved. Re-review changed revisions before integration.
5. For desktop Wasm, assign a new stable ID in the host, register the drawing location and add the reviewed guest to the build and packaging lists. Keep ABI and permissions explicit. Never ship identity −1 or reuse an existing ID. Review any new host capability separately.
6. Build in a clean checkout with `powershell -File mods/build.ps1` and `node mods/package.cjs`. Inspect the generated catalogue diff and credits. Publish a new versioned asset, preserving existing pinned downloads. Update the host URL, exact size and SHA-256 together. Test install, reload and removal in a clean profile. Web and Android integrations require their own platform review and tests.
7. Once shipped, link the release in the issue, label **mod-released** and close it. For a declined proposal, explain why and close without approval.

The app reads a pinned catalogue. Labels track review decisions and never authorize automatic code execution.

[Guest source](src/module.rs) · [Desktop validation](../src/mod_packages.rs) · [Renderer](../src/ui/mod_host.rs) · [Credits](../CREDITS.md)
