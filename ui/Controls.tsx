import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Button, NumberInput, Select, type SelectItem } from "nsh/base";
import { Icon, type IconName } from "./Icons";

export const COLORS = {
  canvas: "#ffffff",
  surfaceSoft: "#fbfbf9",
  surfaceCard: "#f6f6f3",
  secondaryBg: "#e5e5e0",
  hairline: "#dadad3",
  hairlineSoft: "#e5e5e0",
  stone: "#c8c8c1",
  ink: "#000000",
  inkSoft: "#211922",
  body: "#33332e",
  mute: "#62625b",
  ash: "#91918c",
  action: "#17356f",
  actionPressed: "#10285b",
  primary: "#e60023",
  primaryPressed: "#cc001f",
  successDeep: "#103c25",
  successPale: "#c7f0da",
  error: "#9e0a0a",
  errorBg: "#fdf2f2",
  amber: "#a85f00",
  amberBg: "#fef8ec",
  focus: "#435ee5",
} as const;

export function PrimaryButton(props: { label: string; disabled?: boolean; onPress: () => void }) {
  return (
    <Button
      disabled={props.disabled}
      onPress={props.onPress}
      class="w-[168px] shrink h-[40px] px-[16px] rounded-[16px] items-center justify-center bg-[#17356f] hover:bg-[#10285b] active:bg-[#10285b] disabled:bg-[#8d99b3]"
    >
      <Text class="text-[14px] font-semibold tracking-[0.14px] text-white">
        {() => props.label}
      </Text>
    </Button>
  );
}

const secondarySizes = {
  compact: "min-w-[80px] h-[32px] px-[12px]",
  fill: "flex-1 h-[40px]",
  choose: "min-w-[84px] h-[44px] px-[15px]",
  action: "w-[168px] shrink h-[40px] px-[16px]",
};

export function SecondaryButton(props: {
  label: string;
  size?: "compact" | "fill" | "choose";
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <Button
      disabled={props.disabled}
      onPress={props.onPress}
      class={`${secondarySizes[props.size ?? "action"]} rounded-[16px] items-center justify-center bg-[#e5e5e0] hover:bg-[#c8c8c1] active:bg-[#dadad3] disabled:opacity-45`}
    >
      <Text
        class={`${props.size === "compact" ? "text-[12px]" : "text-[14px]"} font-semibold tracking-[0.14px] text-black`}
      >
        {() => props.label}
      </Text>
    </Button>
  );
}

export function DangerButton(props: { label: string; disabled?: boolean; onPress: () => void }) {
  return (
    <Button
      disabled={props.disabled}
      onPress={props.onPress}
      class="w-[168px] shrink h-[40px] px-[16px] rounded-[16px] items-center justify-center bg-[#e60023] active:bg-[#cc001f] disabled:opacity-45"
    >
      <Text class="text-[14px] font-semibold tracking-[0.14px] text-white">
        {() => props.label}
      </Text>
    </Button>
  );
}

export function CircleIconButton(props: {
  icon: IconName;
  label: string;
  size?: number;
  iconSize?: number;
  disabled?: boolean;
  onPress: () => void;
}) {
  const size = () => props.size ?? 28;
  return (
    <Button
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      style={{ width: size(), height: size() }}
      class="rounded-full items-center justify-center bg-[#e5e5e0] active:bg-[#dadad3] disabled:opacity-40"
    >
      <Icon name={props.icon} size={props.iconSize ?? 14} color={COLORS.inkSoft} />
    </Button>
  );
}

export function StepCard(props: { step: string; title: string; children?: JSX.Element }) {
  return (
    <View
      testID={`step-${props.step}`}
      class="bg-white border border-[#e5e5e0] rounded-[16px] px-[16px] py-[14px] gap-[10px]"
    >
      <View class="flex-row items-center gap-[10px]">
        <View class="w-[24px] h-[24px] rounded-full bg-[#e5e5e0] items-center justify-center">
          <Text class="text-[12px] font-semibold tracking-[0.14px] text-[#62625b]">
            {() => props.step}
          </Text>
        </View>
        <Text class="text-[15px] font-semibold tracking-[0.14px] text-black">
          {() => props.title}
        </Text>
      </View>
      {props.children}
    </View>
  );
}

export function Field(props: { label: string; children?: JSX.Element }) {
  return (
    <View class="flex-1 min-w-0 gap-[5px]">
      <Text class="text-[12px] leading-[16.8px] font-semibold tracking-[0.14px] text-[#62625b]">
        {() => props.label}
      </Text>
      {props.children}
    </View>
  );
}

export function StyledSelect<T extends string>(props: {
  value: T;
  items: SelectItem[];
  mode?: boolean;
  disabled?: boolean;
  onChange: (value: T) => void;
}) {
  const selectedLabel = () => {
    const found = props.items.find((item) => item.value === props.value);
    return found?.title ?? props.items[0]?.title ?? "";
  };

  return (
    <Select
      items={props.items}
      value={props.value}
      disabled={props.disabled}
      onChange={({ value }) => {
        if (value !== null) {
          props.onChange(value as T);
        }
      }}
      trigger={
        <View class="w-full h-[44px] pl-[15px] pr-[14px] rounded-[16px] border border-[#c8c8c1] hover:border-[#91918c] bg-white flex-row items-center justify-between gap-[8px]">
          <Text
            class={`flex-1 text-black line-clamp-1 ${props.mode ? "text-[14px]" : "text-[13px] font-semibold tracking-[0.14px]"}`}
          >
            {selectedLabel}
          </Text>
          <Icon name="chevronDown" size={14} color={COLORS.mute} />
        </View>
      }
      popupClass="bg-white border border-[#dadad3] rounded-[12px] p-[4px] shadow-md"
      listClass="max-h-[260px]"
      itemClass="px-[10px] py-[8px] rounded-[8px] text-[14px] text-[#211922] focus:bg-[#f6f6f3] selected:bg-[#e5e5e0] selected:font-semibold"
    />
  );
}

export function StyledNumberInput(props: {
  value: number;
  min: number;
  max: number;
  step?: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}) {
  return (
    <NumberInput
      value={props.value}
      min={props.min}
      max={props.max}
      step={props.step ?? 1}
      disabled={props.disabled}
      onChange={({ value }) => {
        if (value !== null) {
          const clamped = Math.max(props.min, Math.min(props.max, Math.round(value)));
          props.onChange(clamped);
        }
      }}
      controlsRight
      class="h-[44px] pl-[15px] pr-[15px] rounded-[16px] border border-[#c8c8c1] hover:border-[#91918c] focus-within:border-[#435ee5] bg-white flex-row items-center"
      inputClass="flex-1 h-[42px] text-[13px] font-semibold tracking-[0.14px] text-black text-left bg-transparent"
      controlsClass="w-[13px] h-[16px] rounded-[4px] overflow-hidden bg-[#f3f3f3]"
      decrementButtonClass="border-t border-[#dadad3] h-[8px] items-center justify-center hover:bg-[#dadad3] disabled:opacity-35"
      incrementButtonClass="h-[8px] items-center justify-center hover:bg-[#dadad3] disabled:opacity-35"
      decrementButton={<Icon name="chevronDown" size={13} color={COLORS.body} />}
      incrementButton={
        <View style={{ transform: [{ rotate: "180deg" }] }}>
          <Icon name="chevronDown" size={13} color={COLORS.body} />
        </View>
      }
    />
  );
}

export function Choice(props: {
  value: boolean;
  yes: string;
  no: string;
  onChange: (value: boolean) => void;
}) {
  return (
    <StyledSelect
      value={props.value ? "yes" : "no"}
      items={[
        { value: "no", title: props.no },
        { value: "yes", title: props.yes },
      ]}
      onChange={(value) => props.onChange(value === "yes")}
    />
  );
}
