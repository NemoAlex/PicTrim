import type { StatusKind } from "./batch";
import { List, Scroll, Text, View } from "nsh";
import { Progress } from "nsh/base";
import type { BatchProgress, BatchSettings, FailureEntry, WarningEntry } from "pictrim/native";
import { Icon } from "./Icons";
import { COLORS } from "./Controls";
import { basename, formatBytes } from "./format";
import { getCopy, localizeBackendMessage, outputFormatLabel } from "./i18n";

export function RunView(props: {
  settings: () => BatchSettings;
  statusKind: () => StatusKind;
  statusTitle: () => string;
  statusMessage: () => string;
  currentFile: () => string;
  fraction: () => number | null;
  progress: () => BatchProgress | null;
  logs: () => string[];
  failures: () => FailureEntry[];
  warnings: () => WarningEntry[];
}) {
  const copy = () => getCopy();

  const statusTone = () => {
    switch (props.statusKind()) {
      case "running":
        return { bg: "bg-[#f6f6f3]", badgeBg: "bg-[#17356f]", badgeText: "text-white" };
      case "done":
        return { bg: "bg-[#c7f0da]", badgeBg: "bg-[#103c25]", badgeText: "text-white" };
      case "cancelled":
        return { bg: "bg-[#fef8ec]", badgeBg: "bg-[#a85f00]", badgeText: "text-white" };
      case "error":
        return { bg: "bg-[#fdf2f2]", badgeBg: "bg-[#9e0a0a]", badgeText: "text-white" };
      default:
        return { bg: "bg-[#f6f6f3]", badgeBg: "bg-[#e5e5e0]", badgeText: "text-[#211922]" };
    }
  };

  const percent = () => Math.round((props.fraction() ?? 0) * 100);

  const savedStats = () => {
    const p = props.progress();
    if (!p || p.totalSrcBytes <= 0) return null;
    const saved = p.totalSrcBytes - p.totalDstBytes;
    const pct = Math.round(((p.totalSrcBytes - p.totalDstBytes) / p.totalSrcBytes) * 100);
    return { src: p.totalSrcBytes, dst: p.totalDstBytes, saved, pct };
  };

  const sourceLabel = () => {
    const sources = props.settings().inputSources;
    return sources.length === 1 ? basename(sources[0]) : copy().summarySources(sources.length);
  };

  const sizeLabel = () => {
    const s = props.settings();
    if (s.resizeMode === "fitLongestSide") return copy().summaryLongestSide(s.maxSide);
    if (s.resizeMode === "fitWidth") return copy().summaryWidth(s.width);
    if (s.resizeMode === "fitHeight") return copy().summaryHeight(s.height);
    return `${s.width}x${s.height}px`;
  };

  const summaryChips = () => {
    const s = props.settings();
    const c = copy();
    return [
      sizeLabel(),
      s.rotation === "auto" ? c.autoRotation : c.manualRotation,
      ...(s.resizeMode === "fixedCrop"
        ? []
        : [s.allowUpscale ? c.allowUpscale : c.disallowUpscale]),
      c.qualitySummary(s.quality),
      outputFormatLabel(s.outputFormat, c),
      c.concurrencySummary(s.concurrency),
      s.copyNonImages ? c.copyNonImagesSummary : c.ignoreNonImagesSummary,
      s.skipExisting ? c.skipExistingSummary : c.overwriteExistingSummary,
    ];
  };

  function MetricBox(metricProps: { label: string; value: number; bad?: boolean }) {
    return (
      <View class="flex-1 bg-white border border-[#e5e5e0] rounded-[12px] p-[12px] gap-[4px]">
        <Text class="text-[12px] text-[#62625b]">{() => metricProps.label}</Text>
        <Text
          class={`text-[20px] font-bold ${
            metricProps.bad && metricProps.value > 0 ? "text-[#9e0a0a]" : "text-black"
          }`}
        >
          {() => String(metricProps.value)}
        </Text>
      </View>
    );
  }

  return (
    <View class="gap-[14px] pb-[12px]">
      {/* Summary bar */}
      <View class="bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] p-[14px] gap-[10px]">
        <View class="flex-row items-center gap-[8px] flex-wrap">
          <View class="flex-row items-center gap-[6px] px-[10px] py-[4px] rounded-full bg-white border border-[#e5e5e0]">
            <Icon name="folder" size={13} color={COLORS.inkSoft} />
            <Text class="text-[12px] font-semibold text-[#211922]">{sourceLabel}</Text>
          </View>
          <Text class="text-[12px] text-[#62625b]">→</Text>
          <View class="flex-row items-center gap-[6px] px-[10px] py-[4px] rounded-full bg-white border border-[#e5e5e0]">
            <Icon name="folder" size={13} color={COLORS.inkSoft} />
            <Text class="text-[12px] font-semibold text-[#211922]">
              {() => basename(props.settings().outputDir)}
            </Text>
          </View>
        </View>
        <View class="flex-row items-center gap-[6px] flex-wrap">
          <Each of={summaryChips()} key="index">
            {(chip) => (
              <View class="px-[8px] py-[3px] rounded-full bg-[#e5e5e0]">
                <Text class="text-[11px] font-medium text-[#33332e]">{chip}</Text>
              </View>
            )}
          </Each>
        </View>
      </View>

      {/* Progress & stats */}
      <View class={`rounded-[16px] border border-[#e5e5e0] p-[18px] gap-[12px] ${statusTone().bg}`}>
        <View class="flex-row items-center justify-between gap-[12px]">
          <View class="flex-row items-center gap-[10px] flex-1 min-w-0">
            <View class={`px-[10px] py-[3px] rounded-full ${statusTone().badgeBg}`}>
              <Text class={`text-[12px] font-bold ${statusTone().badgeText}`}>
                {() => props.statusTitle() || copy().waitTitle}
              </Text>
            </View>
            <If when={Boolean(props.progress()?.total || props.progress()?.processed)}>
              <Text class="text-[13px] font-semibold text-[#33332e]">
                {() => `${props.progress()?.processed ?? 0} / ${props.progress()?.total ?? "…"}`}
              </Text>
            </If>
          </View>
          <If when={props.fraction() !== null}>
            <Text class="text-[15px] font-bold text-[#211922]">{() => `${percent()}%`}</Text>
          </If>
        </View>

        <Progress
          value={percent()}
          indeterminate={props.statusKind() === "running" && props.fraction() === null}
          trackClass="h-[10px] w-full rounded-full bg-white/80 overflow-hidden border border-[#e5e5e0]"
          indicatorClass="h-full rounded-full bg-[#17356f]"
        />

        <Text class="text-[13px] text-[#33332e]">
          {() => props.currentFile() || props.statusMessage() || copy().waitMessage}
        </Text>

        <If when={savedStats() !== null}>
          {() => {
            const stats = savedStats()!;
            return (
              <View class="flex-row items-center justify-between bg-white border border-[#e5e5e0] rounded-[12px] px-[14px] py-[10px]">
                <Text class="text-[13px] font-semibold text-[#211922]">
                  {() => `${formatBytes(stats.src)} → ${formatBytes(stats.dst)}`}
                </Text>
                <View
                  class={`px-[10px] py-[3px] rounded-full ${
                    stats.pct >= 0 ? "bg-[#c7f0da]" : "bg-[#fdf2f2]"
                  }`}
                >
                  <Text
                    class={`text-[12px] font-bold ${
                      stats.pct >= 0 ? "text-[#103c25]" : "text-[#9e0a0a]"
                    }`}
                  >
                    {() =>
                      `${Math.abs(stats.pct)}% ${stats.pct >= 0 ? copy().saved : copy().increased}`
                    }
                  </Text>
                </View>
              </View>
            );
          }}
        </If>

        <View class="flex-row gap-[10px]">
          <MetricBox label={copy().generatedImages} value={props.progress()?.images ?? 0} />
          <If when={(props.progress()?.pdfs ?? 0) > 0}>
            <MetricBox label={copy().processedPdfs} value={props.progress()?.pdfs ?? 0} />
            <MetricBox
              label={copy().embeddedImages}
              value={props.progress()?.embeddedImages ?? 0}
            />
          </If>
          <If when={(props.progress()?.copied ?? 0) > 0}>
            <MetricBox label={copy().copied} value={props.progress()?.copied ?? 0} />
          </If>
          <MetricBox label={copy().skipped} value={props.progress()?.skipped ?? 0} />
          <MetricBox label={copy().failed} value={props.progress()?.failed ?? 0} bad />
        </View>
      </View>

      {/* Logs */}
      <View class="bg-[#f6f6f3] border border-[#e5e5e0] rounded-[16px] p-[16px] gap-[8px]">
        <Text class="text-[14px] font-bold text-black">{() => copy().logsTitle}</Text>
        <If
          when={props.logs().length > 0}
          else={<Text class="text-[13px] text-[#62625b]">{() => copy().emptyLogs}</Text>}
        >
          <Scroll
            class="max-h-[160px] bg-white border border-[#e5e5e0] rounded-[10px] p-[10px]"
            contentClass="gap-[4px]"
          >
            <Each of={props.logs()} key="index">
              {(line) => <Text class="text-[12px] text-[#33332e]">{line}</Text>}
            </Each>
          </Scroll>
        </If>
      </View>

      {/* Warnings */}
      <If when={props.warnings().length > 0}>
        <View class="bg-[#fef8ec] border border-[#e5e5e0] rounded-[16px] p-[16px] gap-[8px]">
          <View class="flex-row items-center justify-between">
            <Text class="text-[14px] font-bold text-[#a85f00]">{() => copy().warningsTitle}</Text>
            <Text class="text-[12px] font-semibold text-[#a85f00]">
              {() => copy().warningsSubtitle(props.warnings().length)}
            </Text>
          </View>
          <List
            each={props.warnings()}
            class="h-[150px] bg-white border border-[#e5e5e0] rounded-[10px] p-[10px]"
            contentClass="gap-[6px]"
          >
            {(entry) => (
              <View class="gap-[2px]">
                <Text class="text-[12px] font-semibold text-[#211922]">{() => entry().rel}</Text>
                <Text class="text-[12px] text-[#a85f00]">
                  {() => localizeBackendMessage(entry().message, copy())}
                </Text>
              </View>
            )}
          </List>
        </View>
      </If>

      {/* Failures */}
      <If when={props.failures().length > 0}>
        <View class="bg-[#fdf2f2] border border-[#e5e5e0] rounded-[16px] p-[16px] gap-[8px]">
          <View class="flex-row items-center justify-between">
            <Text class="text-[14px] font-bold text-[#9e0a0a]">{() => copy().failuresTitle}</Text>
            <Text class="text-[12px] font-semibold text-[#9e0a0a]">
              {() => copy().failuresSubtitle(props.failures().length)}
            </Text>
          </View>
          <List
            each={props.failures()}
            class="h-[170px] bg-white border border-[#e5e5e0] rounded-[10px] p-[10px]"
            contentClass="gap-[6px]"
          >
            {(entry) => (
              <View class="gap-[2px]">
                <Text class="text-[12px] font-semibold text-[#211922]">{() => entry().rel}</Text>
                <Text class="text-[12px] text-[#9e0a0a]">
                  {() => localizeBackendMessage(entry().message, copy())}
                </Text>
              </View>
            )}
          </List>
        </View>
      </If>
    </View>
  );
}
