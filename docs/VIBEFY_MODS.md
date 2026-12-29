# Make your first Vibefy mod

[Submit a mod](https://github.com/Spinti1/Vibefy/issues/new?template=mod.yml) · [See submissions](https://github.com/Spinti1/Vibefy/issues?q=is%3Aissue%20label%3Amod) · [Approved ideas](https://github.com/Spinti1/Vibefy/issues?q=is%3Aissue%20label%3Amod-approved)

Build **Pulse**, a row of bars that responds to a beat. You can try it without installing Vibefy or connecting a music account.

![Local preview of Pulse in three playback states](../mods/starter/preview.svg)

## 1. Pick a route

| What you want to make | Where to start |
| --- | --- |
| A visual effect, moving ornament or playback indicator for Windows | Follow the starter below. The desktop host runs WebAssembly (Wasm). |
| A new button, queue behavior, audio filter or feature that needs new data | [Propose the feature](https://github.com/Spinti1/Vibefy/issues/new?template=mod.yml) first. Describe what the host needs to provide. |
| A web or Android version | Choose the platform in the form. These clients have separate integrations. The desktop package won't load there. |

For a proposal you only need the idea, an example of how it should feel and the target platform. For a finished mod include reviewable source. **Only approved, integrated versions appear in Mods.**

## 2. Get the two starter files

Install [Rust with rustup](https://rustup.rs/) and [Node.js LTS](https://nodejs.org/). Restart your terminal. In an empty folder open PowerShell and run the following commands. They download the two source files, which you can read before running them.

```powershell
$base = 'https://raw.githubusercontent.com/Spinti1/Vibefy/main/mods/starter'
New-Item -ItemType Directory -Force mods/starter
Invoke-WebRequest "$base/pulse.rs" -OutFile mods/starter/pulse.rs
Invoke-WebRequest "$base/preview.cjs" -OutFile mods/starter/preview.cjs
```

Already have the repository? Start in its root and skip the downloads.

## 3. Run the preview

```powershell
rustup target add wasm32-unknown-unknown
node mods/starter/preview.cjs
Invoke-Item mods/packages/preview/preview.svg
```

You should see a quiet row of dots on the left and taller bars toward the right. The preview uses simulated playback values. It checks imports, exports, draw limits, bounds and paused repaints. It does not play audio or install anything. Only run code you trust. The preview is a development tool, not a sandbox for reviewing strangers' code.

## 4. Change one thing

Open [pulse.rs](../mods/starter/pulse.rs). Change `0.86 * beat` to `0.48 * beat`. Run the last two commands again. The tallest bars should be shorter. Undo that change and try your own design.

**Working with AI?** Give it the two files and paste this prompt. Replace the first line with your idea.

```text
Goal: make two mirrored waves of rounded bars that settle into dots on pause.
Read mods/starter/pulse.rs and mods/starter/preview.cjs. Edit only pulse.rs.
Keep ABI 1, identity -1, capabilities 0 and the existing signatures.
Use number(0..3) for left, top, width, height, 6 for playing and 17 for beat.
Use emit kinds 3 and 4 for shapes and 8 only while animating.
Keep a fixed upper bound on loops. Handle small sizes and a zero beat.
No new dependencies, URLs, credentials, file access or catalogue changes.
If the host lacks a needed input, explain the missing feature instead of inventing an API.
Run node mods/starter/preview.cjs. Report the actual result and changed files.
If you cannot run it, say so and give me the command.
```

## 5. Know what the host provides

The sample exports `abi()`, `identity()`, `capabilities()` and `render()`. The first three return i32. Render returns nothing. The host chooses where and when to render. The preview identity **−1** cannot be installed. A maintainer assigns a permanent ID during integration.

| Input from `vibefy.number(index)` | Meaning |
| --- | --- |
| 0–3 | Left, top, width, height in UI points. Include the offset when drawing. |
| 4, 5 | Playback position and UI time in seconds |
| 6, 7 | Playing flag and estimated tempo in BPM. Tempo may be a fallback. |
| 8, 9 | Pointer position in the desktop host |
| 17 | Beat pulse. Handle zero when unavailable. |

`vibefy.emit(kind, a, b, c, d, e, f, g, h)` takes an i32 and eight f32 values. Use zero for unused values.

| Preview kind | Arguments in order |
| --- | --- |
| 3 · rectangle | left, top, width, height, corner radius, opacity, palette (−1 for theme), 0 |
| 4 · circle | center X, center Y, radius, opacity, 0, 0, 0, 0 |
| 8 · repaint | FPS (1–60), then seven zeros. Stop requesting frames when paused. |

Desktop limits per module include 1 MiB Wasm, 16 MiB linear memory and 4,096 draw commands per frame. Render has a budget of 2,000,000 fuel units. The preview covers a subset of the host. A passing preview cannot guarantee performance or compatibility. The guest has no direct access to files, network, processes, credentials or arbitrary player controls.

[Desktop host](../src/ui/mod_host.rs) · [Package checks](../src/mod_packages.rs) · [Shipped examples](../mods/src/module.rs)

## 6. Send it for review

1. Put your source and a short README in your own public GitHub repository. Include build steps, license, author credits and a preview. Leave out personal data, tokens, private playlists and generated binaries.
2. On GitHub, open the exact commit you tested. Copy its URL. For example, use `https://github.com/OWNER/REPO/commit/SHA`.
3. Open [Submit a mod](https://github.com/Spinti1/Vibefy/issues/new?template=mod.yml), choose **Ready for review**, paste that link and describe what you tested. Add a screenshot if possible.
4. Follow the issue. If you change the code, reply there with the new commit and test result. Keep one issue per mod.

## 7. What happens after submission?

- **mod** — the submission is public and waiting for review.
- **mod-changes** — a maintainer explains what needs work. Reply on the same issue.
- **mod-approved** — a maintainer has approved the specific revision or proposal described in the issue. An approved idea still needs source review.
- **mod-released** — the reviewed integration has shipped. Check the release link in the issue and open **Mods** on a supported platform.

Only maintainers publish packages. They review permissions and licensing, build from source, test the host integration and pin the package size and SHA-256 in the catalogue. A label, issue attachment or AI-generated file cannot install code on other people's devices. [Maintainer checklist](../mods/README.md)

### If you get stuck

- **Cannot find crate for std** — run the rustup target command in step 3 using the same Rust toolchain.
- **Unexpected repaint** — only send kind 8 when input 6 is positive.
- **Rectangle outside the drawing area** — include the left and top offsets and clamp the dimensions.
- **Need something the host cannot do?** Submit a proposal with the smallest additional input or action that would make it work.
