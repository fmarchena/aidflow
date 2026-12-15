import {
  Ambulance,
  Car,
  Helicopter,
  Motorbike,
  Plane,
  PlaneTakeoff,
  Ship,
  Truck,
  type LucideIcon,
} from "lucide-vue-next";
import type { Kind } from "./live";

// The same silhouettes identify a vehicle on the map, in a manifest and in
// the fleet register. Travel modes in the planning exercise are broader.
const vehicles = {
  truck: Truck,
  car: Car,
  bike: Motorbike,
  boat: Ship,
  plane: Plane,
  small_plane: PlaneTakeoff,
  ambulance: Ambulance,
  helicopter: Helicopter,
  road: Truck,
  sea: Ship,
  river: Ship,
  air: Plane,
} satisfies Record<
  Kind | "bike" | "road" | "sea" | "river" | "air",
  LucideIcon
>;

export function vehicleIcon(kind?: string): LucideIcon {
  return kind && Object.hasOwn(vehicles, kind)
    ? vehicles[kind as keyof typeof vehicles]
    : Truck;
}
