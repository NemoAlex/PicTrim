import { createAnimatedValue, computed, effect, Image, List, signal, Text, View } from "nsh";
import { Button, Dialog } from "nsh/base";
import {
  loadPreviewDirectory,
  renderPreview,
  type BatchSettings,
  type PreviewDirectoryEntry,
  type PreviewImage,
  type PreviewPair,
} from "pictrim/native";
import { CircleIconButton, COLORS, SecondaryButton } from "./Controls";
import { Icon } from "./Icons";
import { formatBytes } from "./format";
import { getCopy, localizeBackendMessage } from "./i18n";

const PAGE_LIMIT = 300;
const MIN_ZOOM = 1;
const MAX_ZOOM = 6;

interface DirectoryNode {
  entry: PreviewDirectoryEntry;
  depth: number;
  expanded: boolean;
  loading: boolean;
  error: string;
  children: DirectoryNode[];
  nextOffset: number | null;
}

type VisibleRow =
  | { kind: "entry"; node: DirectoryNode }
  | { kind: "more"; dirPath: string | null; depth: number; loading: boolean; nextOffset: number };

function isPdfPath(path: string): boolean {
  return path.toLowerCase().endsWith(".pdf");
}

function flattenNodes(
  nodes: DirectoryNode[],
  rootNextOffset: number | null,
  rootLoadingMore: boolean,
  out: VisibleRow[],
) {
  for (const node of nodes) {
    out.push({ kind: "entry", node });
    if (node.entry.kind === "directory" && node.expanded) {
      flattenNodes(node.children, null, false, out);
      if (node.nextOffset !== null || node.loading) {
        out.push({
          kind: "more",
          dirPath: node.entry.path,
          depth: node.depth + 1,
          loading: node.loading,
          nextOffset: node.nextOffset ?? 0,
        });
      }
    }
  }
  if (rootNextOffset !== null) {
    out.push({
      kind: "more",
      dirPath: null,
      depth: 0,
      loading: rootLoadingMore,
      nextOffset: rootNextOffset,
    });
  }
}

function updateNode(
  nodes: DirectoryNode[],
  path: string,
  updater: (node: DirectoryNode) => DirectoryNode,
): DirectoryNode[] {
  return nodes.map((node) => {
    if (node.entry.kind === "directory" && node.entry.path === path) {
      return updater(node);
    }
    if (node.children.length > 0) {
      return { ...node, children: updateNode(node.children, path, updater) };
    }
    return node;
  });
}

function findNode(nodes: DirectoryNode[], path: string): DirectoryNode | null {
  for (const node of nodes) {
    if (node.entry.kind === "directory" && node.entry.path === path) return node;
    if (node.children.length > 0) {
      const found = findNode(node.children, path);
      if (found) return found;
    }
  }
  return null;
}

function findFirstPreviewFile(nodes: DirectoryNode[]): PreviewDirectoryEntry | null {
  for (const node of nodes) {
    if (node.entry.kind === "file" && !isPdfPath(node.entry.path)) return node.entry;
  }
  return null;
}

function imageDetails(img: PreviewImage): string {
  const size = `${img.width}×${img.height}`;
  return img.bytes == null ? size : `${size} · ${formatBytes(img.bytes)}`;
}

function imageDataUri(img: PreviewImage): string {
  return `data:${img.mime};base64,${img.data}`;
}

export function PreviewView(props: { settings: () => BatchSettings; onBack: () => void }) {
  const treeNodes = signal<DirectoryNode[]>([]);
  const rootNextOffset = signal<number | null>(null);
  const rootLoading = signal(true);
  const rootLoadingMore = signal(false);
  const treeError = signal("");

  const selectedPath = signal("");
  const selectedPdfUnsupported = signal(false);
  const rendering = signal(false);
  const renderError = signal("");
  const pair = signal<PreviewPair | null>(null);

  const zoom = signal(MIN_ZOOM);
  const canPan = computed(() => zoom() > MIN_ZOOM);
  // All canvases share native nodes. Drag frames never need to cross into JS.
  const pan = { x: createAnimatedValue(0), y: createAnimatedValue(0) };
  const scale = createAnimatedValue(MIN_ZOOM);
  const transform = [{ translateX: pan.x }, { translateY: pan.y }, { scale }];
  const zoomTarget = signal<"before" | "after" | null>(null);

  let treeGen = 0;
  let renderGen = 0;
  const copy = () => getCopy();

  function setZoom(value: number) {
    const next = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, value));
    if (next === MIN_ZOOM) {
      pan.x.set(0);
      pan.y.set(0);
    }
    scale.set(next);
    zoom.set(next);
  }

  function resetTransform() {
    setZoom(MIN_ZOOM);
  }

  function applyZoom(delta: number) {
    setZoom(zoom() + delta);
  }

  async function selectFile(entry: PreviewDirectoryEntry) {
    const gen = ++renderGen;
    selectedPath.set(entry.path);
    pair.set(null);
    resetTransform();
    if (isPdfPath(entry.path)) {
      selectedPdfUnsupported.set(true);
      pair.set(null);
      renderError.set("");
      rendering.set(false);
      return;
    }

    selectedPdfUnsupported.set(false);
    renderError.set("");
    rendering.set(true);
    try {
      const result = await renderPreview(props.settings(), entry.path);
      if (gen === renderGen) {
        pair.set(result);
      }
    } catch (err) {
      if (gen === renderGen) {
        pair.set(null);
        renderError.set(
          localizeBackendMessage(err instanceof Error ? err.message : String(err), copy()),
        );
      }
    } finally {
      if (gen === renderGen) {
        rendering.set(false);
      }
    }
  }

  async function loadRoot(offset: number) {
    const gen = treeGen;
    if (offset === 0) {
      rootLoading.set(true);
      treeError.set("");
    } else {
      rootLoadingMore.set(true);
    }
    try {
      const page = await loadPreviewDirectory(props.settings(), null, offset, PAGE_LIMIT);
      if (gen !== treeGen) return;
      const mapped: DirectoryNode[] = page.entries.map((entry) => ({
        entry,
        depth: 0,
        expanded: false,
        loading: false,
        error: "",
        children: [],
        nextOffset: null,
      }));
      const merged = offset === 0 ? mapped : [...treeNodes(), ...mapped];
      treeNodes.set(merged);
      rootNextOffset.set(page.nextOffset ?? null);
      if (offset === 0 && !selectedPath()) {
        const first =
          findFirstPreviewFile(merged) ?? merged.find((node) => node.entry.kind === "file")?.entry;
        if (first) {
          void selectFile(first);
        }
      }
    } catch (err) {
      if (gen === treeGen) {
        treeError.set(
          localizeBackendMessage(err instanceof Error ? err.message : String(err), copy()),
        );
      }
    } finally {
      if (gen === treeGen) {
        rootLoading.set(false);
        rootLoadingMore.set(false);
      }
    }
  }

  async function loadDirPage(dirPath: string, depth: number, offset: number) {
    const gen = treeGen;
    treeNodes.update((nodes) =>
      updateNode(nodes, dirPath, (node) => ({ ...node, loading: true, error: "" })),
    );
    try {
      const page = await loadPreviewDirectory(props.settings(), dirPath, offset, PAGE_LIMIT);
      if (gen !== treeGen) return;
      const mapped: DirectoryNode[] = page.entries.map((entry) => ({
        entry,
        depth,
        expanded: false,
        loading: false,
        error: "",
        children: [],
        nextOffset: null,
      }));
      treeNodes.update((nodes) =>
        updateNode(nodes, dirPath, (node) => ({
          ...node,
          expanded: true,
          loading: false,
          children: offset === 0 ? mapped : [...node.children, ...mapped],
          nextOffset: page.nextOffset ?? null,
        })),
      );
    } catch (err) {
      if (gen === treeGen) {
        const msg = localizeBackendMessage(
          err instanceof Error ? err.message : String(err),
          copy(),
        );
        treeNodes.update((nodes) =>
          updateNode(nodes, dirPath, (node) => ({ ...node, loading: false, error: msg })),
        );
      }
    }
  }

  function toggleDir(dirPath: string) {
    const target = findNode(treeNodes(), dirPath);
    if (!target) return;
    if (target.expanded) {
      treeNodes.update((nodes) =>
        updateNode(nodes, dirPath, (node) => ({ ...node, expanded: false })),
      );
      return;
    }
    if (target.children.length > 0) {
      treeNodes.update((nodes) =>
        updateNode(nodes, dirPath, (node) => ({ ...node, expanded: true })),
      );
      return;
    }
    void loadDirPage(dirPath, target.depth + 1, 0);
  }

  // Reload tree when preview settings change.
  effect(() => {
    void props.settings();
    treeGen += 1;
    renderGen += 1;
    treeNodes.set([]);
    rootNextOffset.set(null);
    selectedPath.set("");
    pair.set(null);
    renderError.set("");
    selectedPdfUnsupported.set(false);
    void loadRoot(0);
  });

  const visibleRows = computed(() => {
    const out: VisibleRow[] = [];
    flattenNodes(treeNodes(), rootNextOffset(), rootLoadingMore(), out);
    return out;
  });

  const sizeDeltaBadge = () => {
    const current = pair();
    if (!current?.before.bytes || current.after.bytes == null) return null;
    const saved = current.before.bytes - current.after.bytes;
    const pct = Math.round((Math.abs(saved) / current.before.bytes) * 100);
    return saved >= 0 ? `-${pct}%` : `+${pct}%`;
  };

  function handleWheel(e: { delta: { y: number } }) {
    const step = e.delta.y < 0 ? 0.25 : -0.25;
    applyZoom(step);
  }

  function PreviewCanvas(canvas: { id: string; img: PreviewImage; modal?: boolean }) {
    const src = imageDataUri(canvas.img);
    const dragging = signal(false);
    return (
      <View
        testID={canvas.id}
        onWheel={handleWheel}
        onPinch={({ delta }) => setZoom(zoom() * (1 + delta))}
        pan={canPan() ? pan : undefined}
        panActivation={{ activeOffsetX: 2, activeOffsetY: 2 }}
        onPanStart={() => dragging.set(true)}
        onPanEnd={() => dragging.set(false)}
        style={{
          cursor: canPan() ? (dragging() ? "grabbing" : "grab") : "default",
          overflow: "hidden",
        }}
        class={`flex-1 min-h-0 rounded-[12px] border border-[#e5e5e0] items-center justify-center ${canvas.modal ? "bg-[#f6f6f3] p-[12px]" : "bg-white p-[8px]"}`}
      >
        <View style={{ width: "100%", height: "100%", transform }}>
          <Image src={src} style={{ width: "100%", height: "100%", objectFit: "contain" }} />
        </View>
      </View>
    );
  }

  function PreviewStage(stageProps: {
    label: string;
    img: PreviewImage;
    target: "before" | "after";
    delta?: string | null;
  }) {
    return (
      <View class="flex-1 bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] px-[12px] py-[8px] gap-[6px] min-h-0 min-w-0">
        <View class="flex-row items-center justify-between gap-[8px]">
          <View class="flex-row items-center gap-[8px]">
            <Text class="text-[13px] font-bold text-[#211922]">{() => stageProps.label}</Text>
            <If when={Boolean(stageProps.delta)}>
              <View class="px-[8px] py-[2px] rounded-full bg-[#c7f0da]">
                <Text class="text-[11px] font-bold text-[#103c25]">
                  {() => stageProps.delta ?? ""}
                </Text>
              </View>
            </If>
          </View>
          <View class="flex-row items-center gap-[8px]">
            <Text class="text-[12px] text-[#62625b]">{() => imageDetails(stageProps.img)}</Text>
            <CircleIconButton
              icon="search"
              label={copy().previewZoom}
              size={26}
              iconSize={13}
              onPress={() => zoomTarget.set(stageProps.target)}
            />
          </View>
        </View>

        <PreviewCanvas id={`preview-${stageProps.target}`} img={stageProps.img} />
      </View>
    );
  }

  return (
    <View class="flex-1 gap-[12px] pb-[12px]">
      {/* Header */}
      <View class="flex-row items-center justify-between gap-[12px]">
        <View class="flex-row items-center gap-[12px] flex-1 min-w-0">
          <SecondaryButton label={copy().backButton} size="compact" onPress={props.onBack} />
          <Text class="text-[18px] font-bold text-black">{() => copy().previewTitle}</Text>
          <If when={Boolean(pair()?.rel)}>
            <Text class="flex-1 text-[13px] text-[#62625b] line-clamp-1">
              {() => pair()?.rel ?? ""}
            </Text>
          </If>
        </View>

        <If when={Boolean(pair())}>
          <View class="flex-row items-center gap-[6px]">
            <CircleIconButton
              icon="minus"
              label={copy().previewZoomOut}
              disabled={zoom() <= MIN_ZOOM}
              onPress={() => applyZoom(-0.25)}
            />
            <Button
              accessibilityLabel={copy().previewZoomReset}
              onPress={resetTransform}
              class="h-[28px] px-[10px] rounded-full bg-[#e5e5e0] items-center justify-center"
            >
              <Text class="text-[12px] font-semibold text-[#211922]">
                {() => `${Math.round(zoom() * 100)}%`}
              </Text>
            </Button>
            <CircleIconButton
              icon="plus"
              label={copy().previewZoomIn}
              disabled={zoom() >= MAX_ZOOM}
              onPress={() => applyZoom(0.25)}
            />
          </View>
        </If>
      </View>

      {/* Body: sidebar + stage */}
      <View class="flex-1 flex-row gap-[14px] min-h-0">
        {/* Sidebar tree */}
        <View class="w-[300px] bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] p-[10px]">
          <If
            when={!rootLoading()}
            else={
              <View class="flex-1 items-center justify-center p-[16px]">
                <Text class="text-[13px] text-[#62625b]">{() => copy().previewLoading}</Text>
              </View>
            }
          >
            <If
              when={!treeError()}
              else={
                <View class="p-[12px]">
                  <Text class="text-[13px] text-[#9e0a0a]">{treeError}</Text>
                </View>
              }
            >
              <If
                when={visibleRows().length > 0}
                else={
                  <View class="flex-1 items-center justify-center p-[16px]">
                    <Text class="text-[13px] text-[#62625b]">{() => copy().previewEmpty}</Text>
                  </View>
                }
              >
                <List
                  testID="preview-tree"
                  class="flex-1"
                  contentClass="gap-[2px]"
                  each={visibleRows()}
                  keyExtractor={(row) =>
                    row.kind === "entry"
                      ? JSON.stringify([row.node.entry.path, row.node.entry.rel])
                      : JSON.stringify([row.dirPath, row.nextOffset])
                  }
                >
                  {(row) => {
                    // List recycles cells. Read the current row for both rendering and input.
                    const node = () => {
                      const item = row();
                      return item.kind === "entry" ? item.node : null;
                    };
                    const directory = () => node()?.entry.kind === "directory";
                    const pdf = () => !directory() && isPdfPath(node()?.entry.path ?? "");
                    const active = () => node()?.entry.path === selectedPath();
                    const loading = () => {
                      const item = row();
                      return item.kind === "more" ? item.loading : item.node.loading;
                    };
                    const depth = () => {
                      const item = row();
                      return item.kind === "more" ? item.depth : item.node.depth;
                    };
                    const title = () => {
                      const current = node();
                      if (!current)
                        return loading() ? copy().previewLoading : copy().previewLoadMore;
                      const prefix = directory() ? (current.expanded ? "▾ " : "▸ ") : "";
                      return prefix + current.entry.name;
                    };
                    function press() {
                      const item = row();
                      if (item.kind === "more") {
                        if (item.dirPath)
                          void loadDirPage(item.dirPath, item.depth, item.nextOffset);
                        else void loadRoot(item.nextOffset);
                      } else if (item.node.entry.kind === "directory") {
                        toggleDir(item.node.entry.path);
                      } else {
                        void selectFile(item.node.entry);
                      }
                    }
                    return (
                      <View class="gap-[2px]">
                        <Button
                          disabled={loading()}
                          onPress={press}
                          style={{ paddingLeft: 8 + depth() * 14 }}
                          class={`flex-row items-center gap-[6px] py-[6px] pr-[8px] rounded-[8px] ${active() ? "bg-[#211922]" : "hover:bg-[#e5e5e0]"}`}
                        >
                          <If when={Boolean(node())}>
                            <Icon
                              name={directory() ? "folder" : pdf() ? "file" : "image"}
                              size={14}
                              color={active() ? "#ffffff" : COLORS.mute}
                            />
                          </If>
                          <Text
                            class={`flex-1 text-[13px] line-clamp-1 ${active() ? "text-white font-semibold" : "text-[#211922]"}`}
                          >
                            {title}
                          </Text>
                          <If when={pdf()}>
                            <View class="px-[6px] py-[1px] rounded-[4px] bg-[#e5e5e0]">
                              <Text class="text-[10px] font-bold text-[#62625b]">PDF</Text>
                            </View>
                          </If>
                        </Button>
                        <If when={Boolean(node()?.error)}>
                          <Text
                            style={{ paddingLeft: 24 + depth() * 14 }}
                            class="text-[11px] text-[#9e0a0a]"
                          >
                            {() => node()?.error ?? ""}
                          </Text>
                        </If>
                      </View>
                    );
                  }}
                </List>
              </If>
            </If>
          </If>
        </View>

        {/* Right comparison stage */}
        <View class="flex-1 min-w-0">
          <If when={selectedPdfUnsupported()}>
            <View class="flex-1 bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] items-center justify-center p-[24px]">
              <Text class="text-[14px] text-[#62625b] text-center">
                {() => copy().previewPdfUnsupported}
              </Text>
            </View>
          </If>

          <If when={!selectedPdfUnsupported() && rendering()}>
            <View class="flex-1 bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] items-center justify-center p-[24px]">
              <Text class="text-[14px] text-[#62625b]">{() => copy().previewRendering}</Text>
            </View>
          </If>

          <If when={!selectedPdfUnsupported() && !rendering() && Boolean(renderError())}>
            <View class="flex-1 bg-[#fdf2f2] border border-[#e5e5e0] rounded-[16px] items-center justify-center p-[24px]">
              <Text class="text-[14px] text-[#9e0a0a]">{renderError}</Text>
            </View>
          </If>

          <If when={!selectedPdfUnsupported() && !rendering() && !renderError() && Boolean(pair())}>
            {() => {
              const p = pair()!;
              return (
                <View class="flex-1 flex-col gap-[12px] min-h-0">
                  <PreviewStage label={copy().previewBefore} img={p.before} target="before" />
                  <PreviewStage
                    label={copy().previewAfter}
                    img={p.after}
                    target="after"
                    delta={sizeDeltaBadge()}
                  />
                </View>
              );
            }}
          </If>

          <If when={!selectedPdfUnsupported() && !rendering() && !renderError() && !pair()}>
            <View class="flex-1 bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] items-center justify-center p-[24px]">
              <Text class="text-[14px] text-[#62625b]">{() => copy().previewSelectHint}</Text>
            </View>
          </If>
        </View>
      </View>

      {/* Fullscreen Zoom Modal */}
      <Dialog
        open={zoomTarget() !== null}
        onOpenChange={({ open }) => {
          if (!open) zoomTarget.set(null);
        }}
        backdropClass="bg-black/60"
        class="w-[90%] h-[88%] bg-white rounded-[18px] p-[16px] gap-[12px]"
      >
        <If when={zoomTarget() !== null && Boolean(pair())}>
          {() => {
            const currentPair = pair()!;
            const target = zoomTarget()!;
            const img = target === "before" ? currentPair.before : currentPair.after;
            const title = target === "before" ? copy().previewBefore : copy().previewAfter;
            return (
              <View class="flex-1 gap-[12px]">
                <View class="flex-row items-center justify-between gap-[12px]">
                  <View class="flex-row items-center gap-[10px]">
                    <Text class="text-[16px] font-bold text-black">{() => title}</Text>
                    <Text class="text-[13px] text-[#62625b]">{() => imageDetails(img)}</Text>
                  </View>
                  <View class="flex-row items-center gap-[8px]">
                    <CircleIconButton
                      icon="minus"
                      label={copy().previewZoomOut}
                      disabled={zoom() <= MIN_ZOOM}
                      onPress={() => applyZoom(-0.25)}
                    />
                    <Button
                      accessibilityLabel={copy().previewZoomReset}
                      onPress={resetTransform}
                      class="h-[28px] px-[10px] rounded-full bg-[#e5e5e0] items-center justify-center"
                    >
                      <Text class="text-[12px] font-semibold text-[#211922]">
                        {() => `${Math.round(zoom() * 100)}%`}
                      </Text>
                    </Button>
                    <CircleIconButton
                      icon="plus"
                      label={copy().previewZoomIn}
                      disabled={zoom() >= MAX_ZOOM}
                      onPress={() => applyZoom(0.25)}
                    />
                    <CircleIconButton
                      icon="close"
                      label={copy().closePreviewZoom}
                      onPress={() => zoomTarget.set(null)}
                    />
                  </View>
                </View>

                <PreviewCanvas id="preview-modal" img={img} modal />
              </View>
            );
          }}
        </If>
      </Dialog>
    </View>
  );
}
