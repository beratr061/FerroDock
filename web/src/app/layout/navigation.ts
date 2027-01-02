import { CubeIcon, GearSixIcon, HardDrivesIcon, HouseIcon } from "@/shared/icons";

export const NAV_ITEMS = [
  { to: "/", key: "overview", Icon: HouseIcon },
  { to: "/projects", key: "projects", Icon: CubeIcon },
  { to: "/servers", key: "servers", Icon: HardDrivesIcon },
  { to: "/settings", key: "settings", Icon: GearSixIcon },
] as const;
