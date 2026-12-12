import { computed, effect, List, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import {
  classifySources,
  fileUriToPath,
  maxConcurrency,
  pickFiles,
  pickFolders,
  type BatchSettings,
  type CropHorizontal,
  type CropVertical,
  type OutputFormat,
  type ResizeMode,
  type Rotation,
  type SourceEntry,
} from "pictrim/native";
import {
  COLORS,
  Field,
  SecondaryButton,
  StepCard,
  StyledNumberInput,
  StyledSelect,
  Choice,
} from "./Controls";
import { Icon } from "./Icons";
import { basename } from "./format";
import { getCopy } from "./i18n";

const concurrencyLimit = maxConcurrency();

function isImageEntry(entry: SourceEntry): boolean {
  return entry.kind === "file" && entry.supported && !entry.path.toLowerCase().endsWith(".pdf");
}

export function SettingsForm(props: {
  settings: () => BatchSettings;
  onUpdate: (patch: Partial<BatchSettings>) => void;
}) {
  const sources = signal<SourceEntry[]>([]);
  const sourceError = signal("");
  let known = new Map<string, SourceEntry>();
  const dropActive = signal(false);
  const showAllSources = signal(false);
  let refreshGen = 0;

  const copy = () => getCopy();

  const paths = computed(() => props.settings().inputSources);
  effect(() => {
    const inputPaths = paths();
    const gen = ++refreshGen;
    if (inputPaths.length <= 5) {
      showAllSources.set(false);
    }
    if (inputPaths.length === 0) {
      known.clear();
      sources.set([]);
      return;
    }
    const missing = inputPaths.filter((path) => !known.has(path));
    function refresh(entries: SourceEntry[]) {
      if (gen !== refreshGen) return;
      for (const entry of entries) known.set(entry.path, entry);
      const current = inputPaths.flatMap((path) => known.get(path) ?? []);
      known = new Map(current.map((entry) => [entry.path, entry]));
      sources.set(current);
    }
    if (!missing.length) refresh([]);
    else void classifySources(missing).then(refresh).catch(showError);
  });

  const visibleSources = () => {
    const all = sources();
    if (showAllSources() || all.length <= 5) return all;
    return all.slice(0, 5);
  };

  const hiddenCount = () => Math.max(0, sources().length - visibleSources().length);

  function showError(err: unknown) {
    sourceError.set(err instanceof Error ? err.message : String(err));
    return [] as string[];
  }

  async function addPaths(rawPaths: string[]) {
    if (rawPaths.length === 0) return;
    sourceError.set("");
    try {
      const entries = await classifySources(rawPaths);
      const current = props.settings().inputSources;
      const seen = new Set(current);
      const next = [...current];
      for (const entry of entries) {
        if (!entry.supported) continue;
        if (!seen.has(entry.path)) {
          known.set(entry.path, entry);
          seen.add(entry.path);
          next.push(entry.path);
        }
      }
      if (next.length !== current.length) {
        props.onUpdate({ inputSources: next });
      }
    } catch (err) {
      showError(err);
    }
  }

  async function handlePickFiles() {
    const paths = await pickFiles(copy().selectFilesTitle).catch(showError);
    await addPaths(paths);
  }

  async function handlePickFolders() {
    const paths = await pickFolders(copy().selectFolderTitle, true).catch(showError);
    await addPaths(paths);
  }

  async function handlePickOutputFolder() {
    const paths = await pickFolders(copy().selectFolderTitle, false).catch(showError);
    if (paths[0]) {
      props.onUpdate({ outputDir: paths[0] });
    }
  }

  function removeSource(path: string) {
    props.onUpdate({
      inputSources: props.settings().inputSources.filter((item) => item !== path),
    });
  }

  const s = () => props.settings();
  const mode = () => s().resizeMode;
  const isLongestSide = () => mode() === "fitLongestSide";
  const isFitBox = () => mode() === "fitBox";
  const isFixedCrop = () => mode() === "fixedCrop";

  const upscaleLabel = () => {
    const c = copy();
    switch (mode()) {
      case "fitLongestSide":
        return c.upscaleToLongestSide;
      case "fitBox":
        return c.upscaleToFit;
      case "fitWidth":
        return c.upscaleToWidth;
      case "fitHeight":
        return c.upscaleToHeight;
      default:
        return c.allowUpscale;
    }
  };

  const shortfall = () => {
    const c = copy();
    switch (mode()) {
      case "fitWidth":
        return c.widthShortfall;
      case "fitHeight":
        return c.heightShortfall;
      case "fitLongestSide":
        return c.longestSideShortfall;
      default:
        return c.sizeShortfall;
    }
  };

  return (
    <View class="gap-[10px]">
      <StepCard step="1" title={copy().sourceTaskTitle}>
        <View
          testID="source-drop"
          onFileDragEnter={() => dropActive.set(true)}
          onFileDragLeave={() => dropActive.set(false)}
          onFileDrop={(e) => {
            dropActive.set(false);
            const resolved = e.uris
              .map((uri) => fileUriToPath(uri))
              .filter((p): p is string => Boolean(p));
            void addPaths(resolved);
          }}
          class={`rounded-[16px] border p-[12px] gap-[10px] ${dropActive() ? "bg-[#fff2f4] border-[#e60023]" : sources().length ? "bg-[#fbfbf9] border-[#e5e5e0]" : "bg-[#f6f6f3] border-[#c8c8c1]"}`}
          style={{ borderStyle: sources().length ? "solid" : "dashed" }}
        >
          <View class="flex-row items-center justify-between">
            <Text class="text-[15px] font-semibold tracking-[0.14px] text-black">
              {() =>
                s().inputSources.length
                  ? copy().inputSourceCount(s().inputSources.length)
                  : copy().dropFilesOrFolders
              }
            </Text>
            <If when={s().inputSources.length > 0}>
              <SecondaryButton
                label={copy().clear}
                size="compact"
                onPress={() => props.onUpdate({ inputSources: [] })}
              />
            </If>
          </View>
          <If when={Boolean(sourceError())}>
            <Text class="text-[13px] text-[#9e0a0a]">{sourceError}</Text>
          </If>
          <If
            when={sources().length > 0}
            else={
              <View
                class="h-[58px] border border-[#dadad3] rounded-[16px] items-center justify-center"
                style={{ borderStyle: "dashed" }}
              >
                <Text class="text-[14px] text-[#62625b]">{() => copy().dropHere}</Text>
              </View>
            }
          >
            <View class="gap-[6px] pr-[2px]">
              <List
                each={visibleSources()}
                keyExtractor={(entry) => entry.path}
                style={{ height: Math.min(6, visibleSources().length) * 42 - 6 }}
                contentClass="gap-[6px]"
              >
                {(entry) => (
                  <View
                    class={`flex-row h-[36px] pl-[10px] pr-[7px] rounded-full items-center bg-white gap-[8px] ${entry().kind === "missing" ? "border border-[#9e0a0a]" : ""}`}
                  >
                    <View class="w-[28px] h-[28px] items-center justify-center rounded-full bg-[#e5e5e0]">
                      <Icon
                        name={
                          entry().kind === "directory"
                            ? "folder"
                            : entry().kind === "missing"
                              ? "warning"
                              : isImageEntry(entry())
                                ? "image"
                                : "file"
                        }
                        size={16}
                        color={entry().kind === "missing" ? COLORS.error : COLORS.mute}
                      />
                    </View>
                    <Text
                      tooltip={entry().path}
                      class="flex-1 text-[14px] font-semibold tracking-[0.14px] text-[#211922] line-clamp-1"
                    >
                      {() => basename(entry().path)}
                    </Text>
                    <If when={entry().kind === "missing"}>
                      <Text class="text-[12px] text-[#9e0a0a]">
                        {() => copy().sourceKindMissing}
                      </Text>
                    </If>
                    <Button
                      accessibilityLabel={`${copy().removeSource}: ${basename(entry().path)}`}
                      onPress={() => removeSource(entry().path)}
                      class="w-[30px] h-[30px] rounded-full items-center justify-center bg-[#f6f6f3] hover:bg-[#e5e5e0]"
                    >
                      <Icon name="close" size={14} color={COLORS.mute} />
                    </Button>
                  </View>
                )}
              </List>
              <If when={sources().length > 5}>
                <Button
                  class="self-start h-[30px] px-[12px] rounded-full justify-center hover:bg-[#e5e5e0]"
                  onPress={() => showAllSources.set(!showAllSources())}
                >
                  <Text class="text-[12px] font-semibold tracking-[0.14px] text-[#62625b]">
                    {() =>
                      showAllSources() ? copy().collapseSources : copy().moreSources(hiddenCount())
                    }
                  </Text>
                </Button>
              </If>
            </View>
          </If>
          <View class="flex-row gap-[6px]">
            <SecondaryButton
              size="fill"
              label={copy().addFiles}
              onPress={() => void handlePickFiles()}
            />
            <SecondaryButton
              size="fill"
              label={copy().addFolders}
              onPress={() => void handlePickFolders()}
            />
          </View>
        </View>
      </StepCard>

      <StepCard step="2" title={copy().outputTaskTitle}>
        <View class="flex-row items-center gap-[8px]">
          <Input
            value={s().outputDir}
            placeholder={copy().outputPlaceholder}
            onChange={({ value }) => props.onUpdate({ outputDir: value })}
            class="flex-1 h-[44px] px-[15px] rounded-[16px] border border-[#c8c8c1] bg-[#f6f6f3] text-[13px] font-semibold tracking-[0.14px] text-[#62625b] hover:border-[#91918c] focus:border-[#435ee5]"
          />
          <SecondaryButton
            size="choose"
            label={copy().choose}
            onPress={() => void handlePickOutputFolder()}
          />
        </View>
      </StepCard>

      <StepCard step="3" title={copy().resizeStrategyTitle}>
        <View class="w-[420px] max-w-full flex-row">
          <Field label={copy().processingMode}>
            <StyledSelect<ResizeMode>
              mode
              value={s().resizeMode}
              onChange={(resizeMode) => props.onUpdate({ resizeMode })}
              items={[
                { value: "fitLongestSide", title: copy().resizeFitLongestSideTitle },
                { value: "fitBox", title: copy().resizeFitBoxTitle },
                { value: "fitWidth", title: copy().resizeFitWidthTitle },
                { value: "fitHeight", title: copy().resizeFitHeightTitle },
                { value: "fixedCrop", title: copy().resizeFixedCropTitle },
              ]}
            />
          </Field>
        </View>
        <View class="flex-row gap-[10px] items-end">
          <If when={isLongestSide()}>
            <Field label={copy().longestSide}>
              <StyledNumberInput
                value={s().maxSide}
                min={1}
                max={50000}
                onChange={(maxSide) => props.onUpdate({ maxSide })}
              />
            </Field>
          </If>
          <If when={!isLongestSide() && mode() !== "fitHeight"}>
            <Field label={isFitBox() ? copy().maxWidth : copy().targetWidth}>
              <StyledNumberInput
                value={s().width}
                min={1}
                max={50000}
                onChange={(width) => props.onUpdate({ width })}
              />
            </Field>
          </If>
          <If when={!isLongestSide() && mode() !== "fitWidth"}>
            <Field label={isFitBox() ? copy().maxHeight : copy().targetHeight}>
              <StyledNumberInput
                value={s().height}
                min={1}
                max={50000}
                onChange={(height) => props.onUpdate({ height })}
              />
            </Field>
          </If>
          <If when={!isFixedCrop()}>
            <Field label={shortfall()}>
              <Choice
                value={s().allowUpscale}
                no={copy().noUpscale}
                yes={upscaleLabel()}
                onChange={(allowUpscale) => props.onUpdate({ allowUpscale })}
              />
            </Field>
          </If>
          <If when={isFixedCrop()}>
            <Field label={copy().horizontalOverflow}>
              <StyledSelect<CropHorizontal>
                value={s().cropHorizontal}
                onChange={(cropHorizontal) => props.onUpdate({ cropHorizontal })}
                items={[
                  { value: "left", title: copy().cropLeft },
                  { value: "center", title: copy().cropCenter },
                  { value: "right", title: copy().cropRight },
                ]}
              />
            </Field>
            <Field label={copy().verticalOverflow}>
              <StyledSelect<CropVertical>
                value={s().cropVertical}
                onChange={(cropVertical) => props.onUpdate({ cropVertical })}
                items={[
                  { value: "top", title: copy().cropTop },
                  { value: "center", title: copy().cropCenter },
                  { value: "bottom", title: copy().cropBottom },
                ]}
              />
            </Field>
          </If>
          <Field label={copy().rotation}>
            <StyledSelect<Rotation>
              value={s().rotation}
              onChange={(rotation) => props.onUpdate({ rotation })}
              items={[
                { value: "auto", title: copy().autoRotation },
                { value: "rotate0", title: copy().noRotation },
                { value: "rotate90", title: copy().rotate90 },
                { value: "rotate180", title: copy().rotate180 },
                { value: "rotate270", title: copy().rotate270 },
              ]}
            />
          </Field>
          <If when={!isFixedCrop()}>
            <View class="flex-1" />
          </If>
          <If when={!isFixedCrop() && !isFitBox()}>
            <View class="flex-1" />
          </If>
        </View>
      </StepCard>

      <StepCard step="4" title={copy().outputPerformanceTitle}>
        <View class="flex-row gap-[10px] items-end">
          <Field label={copy().outputFormat}>
            <StyledSelect<OutputFormat>
              value={s().outputFormat}
              onChange={(outputFormat) => props.onUpdate({ outputFormat })}
              items={[
                { value: "keep", title: copy().outputKeep },
                { value: "jpg", title: "JPG" },
                { value: "png", title: "PNG" },
                { value: "webp", title: "WebP" },
              ]}
            />
          </Field>
          <Field label={copy().quality}>
            <StyledNumberInput
              value={s().quality}
              min={1}
              max={100}
              onChange={(quality) => props.onUpdate({ quality })}
            />
          </Field>
          <View class="flex-1" />
        </View>
        <View class="flex-row gap-[10px] items-end">
          <Field label={copy().concurrency}>
            <StyledNumberInput
              value={s().concurrency}
              min={1}
              max={concurrencyLimit}
              onChange={(concurrency) => props.onUpdate({ concurrency })}
            />
          </Field>
          <Field label={copy().nonImageFiles}>
            <Choice
              value={s().copyNonImages}
              no={copy().ignoreNonImages}
              yes={copy().copyNonImages}
              onChange={(copyNonImages) => props.onUpdate({ copyNonImages })}
            />
          </Field>
          <Field label={copy().existingFiles}>
            <Choice
              value={!s().skipExisting}
              no={copy().skipExisting}
              yes={copy().overwriteExisting}
              onChange={(overwrite) => props.onUpdate({ skipExisting: !overwrite })}
            />
          </Field>
        </View>
      </StepCard>
    </View>
  );
}
