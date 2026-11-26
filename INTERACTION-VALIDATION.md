# Interaction validation

## Result

The interaction is not ready to treat as settled. The browser pass found source occlusion in landscape, premature pointer dismissal, and keyboard navigation that loses the reading position. Full-book inference and EPUB import remain deferred. No application code or publication text changed during this pass.

## Method and limits

The tested source was commit `87187cf76ed8d43143e69e12e4cd97e93a8ef344`. A fresh release build was served from `dist/` on loopback port 4174. Playwright drove Chromium 156.0.8078.4 at 1440x1000, 390x844, and 844x390. The latter two contexts enabled mobile and touch emulation. Text size was the default 22px for the exploratory pass.

The pass inspected rendered screenshots and the surrounding text for five expressions across the opening four paragraphs. Each expression was positioned near 42% of the reading area's height, activated, inspected, and dismissed. Additional probes covered unsupported text, slow pointer movement, and keyboard help after navigating to Chapter II. The exploratory sequence ran twice with the same reported failures.

This was an agent-driven browser inspection, not a human reading study or physical-phone session. It does not establish first-use discovery rates, comprehension improvement, comfortable dwell timing, screen-reader behavior, or Safari and Firefox compatibility. Touch coordinates do not reproduce finger occlusion or touch accuracy.

## Experience criteria

| Criterion | Observation | Assessment |
| --- | --- | --- |
| Discoverable help | The initial footer says “Sample help in view”. Its button opens instructions with example expressions and keyboard shortcuts. Unsupported text produces no explanation. | A route to instructions exists. The initial surface does not state the hover or tap gesture. Discoverability remains uncertain; no redesign is justified by this inspection alone. |
| Reading position and visible source | All 15 expression activations and dismissals preserved the frame's scroll offset and body markup. Every selected source remained unobscured on desktop and portrait phone. Four of five landscape explanations overlapped their source. Keyboard activation from Chapter II moved back to the opening. | Fails in landscape and for keyboard navigation outside the examples. |
| Predictable dismissal | Moving away, Escape in the existing suite, and tapping unmarked book space dismissed help. Repeating a source tap left help open. A slow pointer transfer into the explanation lost it. | Basic dismissal works. Pointer transfer fails. Touch dismissal is not explained in the edition dialog. Repeated-tap behavior is an observation, not a specified toggle requirement. |
| Reading continuation | The sampled meanings are short and passage-specific. Desktop explanations occupy a margin. Portrait explanations leave the selected expression visible but cover subsequent lines until dismissed. | The content supports continuation in principle. Actual reader benefit remains unmeasured. Landscape occlusion and keyboard jumps interrupt the intended sequence. |

## Reproducible failures

### 1. Landscape explanations cover their source

At 844x390, position “ungeheueren Ungeziefer” near the middle of the reading area and tap it. The explanation covers the wrapped end of the selected expression. The same overlap occurred for “Reisender”, “Tag aus, Tag ein”, and “Der Teufel soll das alles holen!”. “gänzlich undurchführbar” remained unobscured in this sequence.

The placement fallback in `src/reader.rs:986` uses the space above the source when the explanation does not fit below. It clamps the top to the reading area without verifying that the resulting rectangle clears every source line. Staying inside the viewport is insufficient.

Acceptance for a correction: inspect every source rectangle at short viewport heights, including wrapped expressions and enlarged text. The explanation must not intersect the source, and activation must not scroll or reflow the book. Placement changes should remain within the existing reading surface.

Evidence: `test-results/session-landscape-0.png` and the landscape entries in `test-results/interaction-pass.json`.

### 2. Slow movement into the explanation dismisses it

At 1440x1000, hover “unruhigen Träumen”. After help appears, move the pointer in a straight line from the expression's center to the explanation's center using 20 increments with 40ms between increments. Help disappears before the pointer reaches it. The existing suite's fast four-step movement passes.

`src/reader.rs:900` schedules dismissal 180ms after leaving a supported source. This fixed interval does not preserve the explanation during the tested crossing through the gap. `DESIGN.md` requires movement between the source and explanation not to dismiss help prematurely.

Acceptance for a correction: help survives slow movement toward the explanation, remains open over it, and still dismisses when the pointer moves away from both. Increasing a timeout alone needs validation against both behaviors.

Evidence: `test-results/session-desktop-slow-transfer.png` and `helpSurvivesSlowPointerTransfer: false` in `test-results/interaction-pass.json`.

### 3. Keyboard help from Chapter II loses the reading position

Open Contents, choose Chapter II, focus the book, and press `Alt+Down`. Help opens for “eines Morgens” in the opening paragraph instead of remaining near the current passage. The desktop frame scroll offset changed from 26083 to 2031; portrait changed from 38212 to 2398. The desktop and portrait footer then read “Title page” while Chapter I was visible. Landscape also jumped back to Chapter I.

`src/reader.rs:827` cycles the loaded example ranges, starting at index zero when no keyboard cursor exists, and scrolls an offscreen result into view. This behavior is documented as sample exploration, but it does not preserve the current reading context and should not carry forward to full-book help.

Acceptance for a correction: invoking contextual help in a passage without supported examples must not move to another chapter. Keyboard targeting must start from the current reading context. Chapter status must agree with the visible location after any intentional navigation.

Evidence: `test-results/session-phone-keyboard.png` and the `beforeKeyboard` and `afterKeyboard` entries in `test-results/interaction-pass.json`.

## Explanation content

| Expression | Passage-specific assessment |
| --- | --- |
| ungeheueren Ungeziefer | The explanation preserves the unspecified creature rather than asserting a particular insect. |
| Reisender | “Travelling salesman” fits the nearby fabric samples and prevents the holiday-traveller interpretation. |
| gänzlich undurchführbar | “Completely impossible to do” fits Gregor's inability to resume his sleeping position. |
| Tag aus, Tag ein | “Day in, day out” explains the repeated travel rather than translating individual words. |
| Der Teufel soll das alles holen! | “To hell with it all!” preserves frustration rather than a literal invocation. |

These are editorial assessments of the existing examples, not measured comprehension results or evidence that generated explanations will have comparable quality.

## Checks and evidence

`trunk build --release` succeeded. The existing `tests/reader.cjs` suite passed against the separate static server with the installed Chromium executable. The initial default launch failed because Playwright's expected browser revision was absent. A run against the existing port-4173 development server subsequently failed during reload because `#loading` was absent; that environment failure was not diagnosed. The passing run used the isolated static server instead.

Reproduction commands for the passing baseline:

```sh
trunk build --release
python3 -m http.server 4174 --bind 127.0.0.1 --directory dist
# In another shell, using an installed Chromium executable:
READER_URL=http://127.0.0.1:4174 CHROMIUM_PATH=/path/to/chromium node tests/reader.cjs
```

The exploratory driver is `test-results/interaction-pass.cjs`; its output is `test-results/interaction-pass.json`. The driver uses the local browser path and port 4174. Screenshots use the `session-` prefix. These are local, ignored artifacts, not committed regression coverage. The reproductions above remain usable without those artifacts. No Rust tests or lint checks were rerun because no application code changed.

## Next scope

Correct and recheck source placement, pointer transfer, and keyboard targeting before expanding help. Explain touch dismissal alongside activation using the existing instructions. No visual redesign, chat, vocabulary dashboard, import, or library is required for these corrections.

Inference location, permitted outbound context, and latency and cost limits remain undecided. This pass adds no inference service, sends no book text to a model provider, and authorizes no paid service. Those decisions precede full-book implementation; the validation findings do not resolve them.
