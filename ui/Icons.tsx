import { Image } from "nsh";
import chevronDown from "../assets/icons/chevron-down.svg";
import closeIcon from "../assets/icons/close.svg";
import fileIcon from "../assets/icons/file.svg";
import folderIcon from "../assets/icons/folder.svg";
import globeIcon from "../assets/icons/globe.svg";
import imageIcon from "../assets/icons/image.svg";
import minusIcon from "../assets/icons/minus.svg";
import plusIcon from "../assets/icons/plus.svg";
import searchIcon from "../assets/icons/search.svg";
import warningIcon from "../assets/icons/warning.svg";

const ICONS = {
  chevronDown,
  close: closeIcon,
  file: fileIcon,
  folder: folderIcon,
  globe: globeIcon,
  image: imageIcon,
  minus: minusIcon,
  plus: plusIcon,
  search: searchIcon,
  warning: warningIcon,
} as const;

export type IconName = keyof typeof ICONS;

export function Icon(props: { name: IconName; size?: number; color?: string }) {
  const size = () => props.size ?? 16;
  return (
    <Image
      src={ICONS[props.name]}
      style={{
        width: size(),
        height: size(),
        flexShrink: 0,
        tintColor: props.color ?? "currentColor",
      }}
    />
  );
}
