import { computed, mount, Scroll, signal, Text, View } from "nsh";
import { Button, Popover } from "nsh/base";
import { Window } from "nsh/desktop";
import { createBatch } from "./ui/batch";
import { createSettings } from "./ui/settings";
import { COLORS, DangerButton, PrimaryButton, SecondaryButton } from "./ui/Controls";
import { Icon } from "./ui/Icons";
import { PreviewView } from "./ui/PreviewView";
import { RunView } from "./ui/RunView";
import { SettingsForm } from "./ui/SettingsForm";
import {
  currentLanguage,
  getCopy,
  getCopyForLanguage,
  initLanguage,
  setLanguage,
  supportedLanguages,
} from "./ui/i18n";

function PicTrimApp() {
  const { settings, update, ready, error } = createSettings();
  const batch = createBatch();
  const previewOpen = signal(false);
  const languageMenuOpen = signal(false);
  const copy = getCopy;
  void initLanguage();

  const activeView = computed(() => {
    if (batch.statusKind() !== "idle") return "run";
    return previewOpen() ? "preview" : "config";
  });
  const startReady = computed(
    () => ready() && settings().inputSources.length > 0 && Boolean(settings().outputDir.trim()),
  );

  function handleStart() {
    if (!startReady()) return;
    previewOpen.set(false);
    void batch.start(settings());
  }

  return (
    <View class="flex-1 bg-[#fbfbf9]">
      {/* Main workspace */}
      <View class="flex-1 px-[16px] pt-[12px] min-h-0">
        <If when={activeView() === "config"}>
          <Scroll class="flex-1">
            <View class="max-w-[1600px] w-full self-center pb-[6px]">
              <If when={Boolean(error())}>
                <Text class="text-[13px] text-[#9e0a0a]">{error}</Text>
              </If>
              <If when={ready()}>
                <SettingsForm settings={settings} onUpdate={update} />
              </If>
            </View>
          </Scroll>
        </If>

        <If when={activeView() === "preview"}>
          <PreviewView settings={settings} onBack={() => previewOpen.set(false)} />
        </If>

        <If when={activeView() === "run"}>
          <Scroll class="flex-1">
            <View class="max-w-[920px] w-full self-center">
              <RunView
                settings={settings}
                fraction={batch.fraction}
                statusKind={batch.statusKind}
                statusTitle={batch.statusTitle}
                statusMessage={batch.statusMessage}
                currentFile={batch.currentFile}
                progress={batch.progress}
                logs={batch.logs}
                failures={batch.failures}
                warnings={batch.warnings}
              />
            </View>
          </Scroll>
        </If>
      </View>

      {/* Bottom sticky bar */}
      <View class="border-t border-[#e5e5e0] bg-[#fbfbf9] px-[16px] py-[12px] shrink-0 flex-row items-center justify-between gap-[10px]">
        <View class="flex-1 min-w-0 flex-row items-center gap-[10px]">
          <If when={activeView() === "config"}>
            <PrimaryButton
              label={copy().startButton}
              disabled={!startReady()}
              onPress={handleStart}
            />
            <SecondaryButton
              label={copy().previewButton}
              disabled={settings().inputSources.length === 0}
              onPress={() => previewOpen.set(true)}
            />
          </If>

          <If when={activeView() === "preview"}>
            <SecondaryButton label={copy().backButton} onPress={() => previewOpen.set(false)} />
            <PrimaryButton
              label={copy().startButton}
              disabled={!startReady()}
              onPress={handleStart}
            />
          </If>

          <If when={activeView() === "run"}>
            <If
              when={batch.running()}
              else={<SecondaryButton label={copy().backButton} onPress={batch.reset} />}
            >
              <DangerButton label={copy().stopButton} onPress={batch.stop} />
            </If>
          </If>
        </View>
        <Popover
          open={languageMenuOpen()}
          onOpenChange={({ open }) => languageMenuOpen.set(open)}
          placement="top"
          align="end"
          offset={10}
          trigger={
            <Button class="min-w-[112px] h-[36px] px-[12px] rounded-full border border-[#dadad3] bg-white hover:bg-[#f6f6f3] flex-row items-center justify-center gap-[8px]">
              <Icon name="globe" size={17} color={COLORS.mute} />
              <Text class="text-[12px] font-semibold text-[#62625b]">
                {() => copy().languageName}
              </Text>
            </Button>
          }
          popupClass="bg-white border border-[#dadad3] rounded-[12px] p-[6px] min-w-[140px] shadow-md gap-[2px]"
        >
          <Each of={supportedLanguages}>
            {(lang) => {
              const langCode = lang();
              const active = () => currentLanguage() === langCode;
              return (
                <Button
                  onPress={() => {
                    setLanguage(langCode);
                    languageMenuOpen.set(false);
                  }}
                  class={`px-[12px] py-[7px] rounded-[8px] flex-row items-center justify-between ${
                    active() ? "bg-[#f6f6f3]" : "hover:bg-[#fbfbf9]"
                  }`}
                >
                  <Text
                    class={`text-[13px] ${active() ? "font-bold text-black" : "text-[#211922]"}`}
                  >
                    {() => getCopyForLanguage(langCode).languageName}
                  </Text>
                </Button>
              );
            }}
          </Each>
        </Popover>
      </View>
    </View>
  );
}

mount(() => (
  <Window
    id="main"
    title="PicTrim"
    defaultSize={{ width: 1040, height: 852 }}
    minSize={{ width: 1040, height: 852 }}
  >
    {PicTrimApp}
  </Window>
));
