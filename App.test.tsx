import { expect, open, test } from "nsh/test";

const LANGUAGE_NAMES = ["English", "中文", "日本語", "한국어", "Français", "Deutsch"];

test("renders config screen and switches language", async () => {
  const app = await open(".");
  const initialTexts = app.texts();
  expect(initialTexts).toContain("1");
  expect(initialTexts).toContain("2");
  expect(initialTexts).toContain("3");
  expect(initialTexts).toContain("4");

  const currentLanguage = LANGUAGE_NAMES.find((name) => initialTexts.includes(name));
  expect(currentLanguage).toBeDefined();

  await app.press(currentLanguage!);
  const targetLanguage = currentLanguage === "日本語" ? "English" : "日本語";
  await app.press(targetLanguage);

  const updatedTexts = app.texts();
  if (targetLanguage === "日本語") {
    expect(updatedTexts).toContain("開始");
    expect(updatedTexts).toContain("画像と PDF の入力元");
  } else {
    expect(updatedTexts).toContain("Start");
    expect(updatedTexts).toContain("Image and PDF sources");
  }

  // Restore original language so local persisted preference stays unchanged.
  await app.press(targetLanguage);
  await app.press(currentLanguage!);
});

const initial = {
  inputSources: ["photos"],
  outputDir: "Output",
  resizeMode: "fitLongestSide",
  maxSide: 2000,
  width: 2000,
  height: 2000,
  allowUpscale: false,
  cropHorizontal: "center",
  cropVertical: "center",
  rotation: "auto",
  quality: 85,
  concurrency: 1,
  outputFormat: "keep",
  copyNonImages: false,
  skipExisting: true,
};

function openFixture(overrides: Record<string, (...args: any[]) => unknown>) {
  return open(".", {
    width: 1040,
    height: 852,
    platform: "macos",
    storage: { "pictrim-language": "en" },
    modules: {
      "pictrim/native": {
        loadSettings: () => initial,
        saveSettings: () => null,
        classifySources: (paths: string[]) =>
          paths.map((path) => ({ path, kind: "file", supported: true })),
        ...overrides,
      },
    },
  });
}

test("clearing sources resets the suggested output and keeps the next batch separate", async () => {
  const outputs: string[] = [];
  const app = await openFixture({
    pickFiles: () => ["/B/new.png"],
    saveSettings: (s) => {
      outputs.push(s.outputDir);
    },
  });
  await app.press("Clear");
  await app.press("Add files");
  await app.waitUntil(() => outputs.length === 2);
  expect(outputs[0]).toBe("");
  expect(outputs[1].replaceAll("\\", "/")).toBe("/B/Output");
  expect(app.texts()).toContain("new.png");
});

test("unrelated edits do not reclassify paths or reset custom output", async () => {
  let calls = 0;
  let saved = "";
  const app = await openFixture({
    loadSettings: () => ({ ...initial, outputDir: "/custom" }),
    classifySources: () => {
      calls++;
      return [{ path: "photos", kind: "directory", supported: true }];
    },
    saveSettings: (s) => {
      saved = s.outputDir;
    },
  });
  await app.press("Do not upscale");
  await app.press("Upscale to target size");
  await app.waitUntil(() => saved === "/custom");
  expect(calls).toBe(1);
  await app.press("Clear");
  expect(saved).toBe("/custom");
});

test("a failed read never overwrites saved settings", async () => {
  let writes = 0;
  const app = await openFixture({
    loadSettings: () => {
      throw new Error("bad settings");
    },
    saveSettings: () => {
      writes++;
    },
  });
  await app.press("Do not upscale");
  await app.press("Upscale to target size");
  await app.wait(250);
  expect(writes).toBe(0);
  expect(app.texts().some((line) => line.includes("bad settings"))).toBe(true);
});

test("fixed crop hides the inapplicable upscale toggle", async () => {
  const app = await openFixture({ loadSettings: () => ({ ...initial, resizeMode: "fixedCrop" }) });
  expect(app.texts()).toContain("Scale and crop to a fixed size");
  expect(app.texts()).not.toContain("When longest side is smaller");
});

test("preview directory rows update on expand and collapse and explain PDF support", async () => {
  const app = await openFixture({
    loadPreviewDirectory: (_settings, dir) => ({
      entries: dir
        ? [{ kind: "file", path: "/A/photos/sub/a.pdf", name: "a.pdf", rel: "sub/a.pdf" }]
        : [{ kind: "directory", path: "/A/photos/sub", name: "sub", rel: "sub" }],
    }),
  });
  await app.press("Preview");
  await app.waitFor("▸ sub");
  await app.press("▸ sub");
  await app.waitFor("a.pdf");
  expect(app.texts()).toContain("▾ sub");
  await app.press("a.pdf");
  expect(app.texts()).toContain(
    "PDF files are processed during the batch run and are not available in Preview yet.",
  );
  await app.press("▾ sub");
  expect(app.texts()).not.toContain("a.pdf");
});

test("an error report stays visible and preserves actual progress", async () => {
  const app = await openFixture({
    startBatch: () => ({
      progress: {
        phase: "error",
        total: 2,
        processed: 1,
        message: "Output path conflict",
        images: 1,
        pdfs: 0,
        copied: 0,
        skipped: 0,
        failed: 0,
        totalSrcBytes: 0,
        totalDstBytes: 0,
      },
      failures: [],
      warnings: [],
    }),
  });
  await app.press("Start");
  await app.waitFor("Processing error");
  expect(app.texts()).toContain("50%");
  expect(app.texts()).toContain("Output path conflict");
  await app.press("Back");
  expect(app.texts()).toContain("Start");
});

test("a failed save is retried with the next edit", async () => {
  const saved: boolean[] = [];
  const app = await openFixture({
    saveSettings: (s) => {
      saved.push(s.allowUpscale);
      if (saved.length === 1) throw new Error("write failed");
    },
  });
  await app.press("Do not upscale");
  await app.press("Upscale to target size");
  expect(app.texts().some((line) => line.includes("write failed"))).toBe(true);
  await app.press("Upscale to target size");
  await app.press("Do not upscale");
  expect(saved.length).toBe(2);
  expect(saved[1]).toBe(false);
  expect(app.texts().some((line) => line.includes("write failed"))).toBe(false);
});

test("stopping during discovery does not claim 100 percent", async () => {
  const app = await openFixture({
    startBatch: () => ({
      progress: {
        phase: "cancelled",
        total: null,
        processed: 12,
        images: 12,
        pdfs: 0,
        copied: 0,
        skipped: 0,
        failed: 0,
        totalSrcBytes: 0,
        totalDstBytes: 0,
      },
      failures: [],
      warnings: [],
    }),
  });
  await app.press("Start");
  await app.waitFor("Stopped");
  expect(app.texts()).not.toContain("100%");
  expect(app.texts()).toContain("12 / …");
});

test("selecting a PDF clears the previous image error", async () => {
  const app = await openFixture({
    loadPreviewDirectory: () => ({
      entries: ["first.png", "second.pdf"].map((name) => ({
        kind: "file",
        name,
        path: name,
        rel: name,
      })),
    }),
    renderPreview: async () => {
      throw new Error("stale render");
    },
  });
  await app.press("Preview");
  await app.waitFor("second.pdf");
  await app.waitFor("stale render");
  await app.press("second.pdf");

  expect(app.texts()).not.toContain("stale render");
  expect(app.texts()).toContain(
    "PDF files are processed during the batch run and are not available in Preview yet.",
  );
});

test("the four original sections fit above the fixed action bar", async () => {
  const app = await openFixture({
    classifySources: () => [{ path: "photos", kind: "directory", supported: true }],
  });
  await app.waitFor("photos");
  const layout = (name: string) => {
    const box = app.layout(name);
    if (!box) throw new Error("Missing control " + name);
    return box;
  };
  const sections = [1, 2, 3, 4].map((n) => layout("step-" + n));
  for (const [index, box] of sections.entries()) {
    expect(box.x).toBe(16);
    expect(box.width).toBe(1008);
    if (index > 0) {
      const previous = sections[index - 1];
      expect(Math.abs(box.y - previous.y - previous.height - 10) < 1).toBe(true);
    }
  }
  expect(sections[3].y + sections[3].height < layout("Start").y).toBe(true);
  expect(layout("Start").x < layout("Preview").x).toBe(true);
  expect(layout("Preview").x < layout("English").x).toBe(true);
  expect(layout("Mode").y < layout("Rotation").y).toBe(true);
  expect(layout("Concurrency").y > layout("Quality").y).toBe(true);
  expect(layout("Concurrency").y).toBe(layout("Existing files").y);
});

test("output choices keep their original copy and overwrite semantics", async () => {
  let saved = initial;
  const app = await openFixture({
    saveSettings: (value) => {
      saved = value;
    },
  });
  await app.press("Ignore");
  await app.press("Copy to output folder");
  expect(saved.copyNonImages).toBe(true);
  await app.press("Skip and keep existing");
  await app.press("Overwrite");
  expect(saved.skipExisting).toBe(false);
  await app.press("Overwrite");
  await app.press("Skip and keep existing");
  expect(saved.skipExisting).toBe(true);
});

test("changing resize mode keeps crop and rotation in a single row", async () => {
  const app = await openFixture({});
  await app.press("Scale proportionally, limit longest side");
  await app.press("Scale and crop to a fixed size");
  expect(app.texts()).not.toContain("Do not upscale");
  const y = app.layout("Rotation")!.y;
  for (const label of [
    "Target width (px)",
    "Target height (px)",
    "Horizontal overflow",
    "Vertical overflow",
  ]) {
    expect(app.layout(label)!.y).toBe(y);
  }
});

test("landscape previews share the right column above the footer", async () => {
  const image = {
    width: 1920,
    height: 1080,
    bytes: 1000,
    mime: "image/png",
    data: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  };
  const app = await openFixture({
    loadPreviewDirectory: () => ({
      entries: [{ kind: "file", name: "wide.png", path: "wide.png", rel: "wide.png" }],
      nextOffset: null,
    }),
    renderPreview: () => ({ rel: "wide.png", before: image, after: image }),
  });
  expect(app.layout("step-1")!.y).toBe(12);
  await app.press("Preview");
  await app.waitFor("After");
  const before = app.layout("preview-before")!;
  const after = app.layout("preview-after")!;
  const tree = app.layout("preview-tree")!;
  expect(app.layout("Preview")!.y >= 12).toBe(true);
  expect(tree.x + tree.width < before.x).toBe(true);
  expect(before.x).toBe(after.x);
  expect(before.width).toBe(after.width);
  expect(before.width > before.height).toBe(true);
  expect(Math.abs(before.height - after.height) <= 1).toBe(true);
  expect(before.y + before.height < after.y).toBe(true);
  expect(after.y + after.height < app.layout("Start")!.y).toBe(true);
  await app.press("Zoom in");
  expect(app.texts()).toContain("125%");
  // A longer drag must not send a JS style update on every pointer move.
  const beforeDrag = app.workCounts();
  await app.drag("preview-before", { x: 150, y: 50 });
  const afterDrag = app.workCounts();
  expect(afterDrag.layouts).toBe(beforeDrag.layouts);
  expect(afterDrag.ops - beforeDrag.ops <= 2).toBe(true);
  await app.drag("preview-after", { x: -90, y: -50 });
  await app.press("View >> nth=0");
  await app.waitFor("preview-modal");
  await app.press("Zoom in >> nth=0");
  expect(app.texts()).toContain("150%");
  await app.press("Close preview");
  await app.wait(300);
  expect(app.texts()).toContain("150%");
  await app.press("Fit to window");
  expect(app.texts()).toContain("100%");
  for (const index of [0, 1]) {
    if (index === 1) await app.press("Preview");
    await app.waitFor("After");
    expect(app.texts().filter((text) => text === "Back").length).toBe(2);
    await app.press(`Back >> nth=${index}`);
    await app.waitFor("step-1");
  }
});
