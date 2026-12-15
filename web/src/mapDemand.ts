import type { Live } from "./live";
import { display, type T } from "./scenario";

export type Demand = {
  open: number;
  incoming: number;
  covered: number;
  urgent?: boolean;
  unit?: string;
  label?: string;
};

export type NeedLine = {
  key: number | "aid" | "patients" | "displaced";
  name: string;
  unit: string;
  goal: number;
  received: number;
  inbound: number;
  missing: number;
};

export function unitFor(l: NeedLine, value = l.missing) {
  if (value !== 1) return l.unit;
  const singular: Record<string, string> = {
    atenciones: "atención",
    visits: "visit",
    personas: "persona",
    people: "person",
    plazas: "plaza",
    places: "place",
    kits: "kit",
    raciones: "ración",
    cajas: "caja",
    boxes: "box",
    meals: "meal",
    packs: "pack",
  };
  return singular[l.unit] ?? l.unit;
}
export function summarize(lines: NeedLine[], filtered?: NeedLine) {
  const needs = lines.filter((l) => l.missing > 0);
  return {
    open: filtered?.missing ?? needs.length,
    incoming: filtered?.inbound ?? lines.filter((l) => l.inbound > 0).length,
    covered: lines.filter((l) => l.goal > 0 && l.received >= l.goal).length,
    urgent: needs.some((l) => l.key === "patients" || l.key === "aid"),
    label: needs
      .map((l) => l.name + " " + l.missing + " " + unitFor(l))
      .join(", "),
    unit: filtered?.unit,
  } satisfies Demand;
}

export function siteDemands(s: Live, t: T) {
  // A visit and a delivery may share a trip, but cover different requests.
  const reservations = s.bases.map(() => ({
    items: s.items.map(() => 0),
    visits: 0,
    transfers: 0,
  }));
  for (const trip of s.trips) {
    if (trip.done) continue;
    const order = trip.order;
    reservations[order.to].items[order.item] += order.qty;
    if (order.medic != null) reservations[order.to].visits++;
  }
  for (const transfer of s.care?.transfers ?? []) {
    const trip = s.trips[transfer.trip];
    if (trip && !transfer.admitted) reservations[trip.order.to].transfers++;
  }
  return s.bases.map((base, index) => {
    if (base.kind === "hub") return undefined;
    const pending = reservations[index],
      center = s.care?.centers[index];
    const lines: NeedLine[] = [];
    function add(
      key: NeedLine["key"],
      name: string,
      unit: string,
      goal: number,
      received: number,
      inbound: number,
    ) {
      lines.push({
        key,
        name,
        unit,
        goal,
        received,
        inbound,
        missing: Math.max(0, goal - received - inbound),
      });
    }
    s.items.forEach((item, i) =>
      add(
        i,
        item.name === "Botiquines"
          ? t("Botiquines", "First aid kits")
          : display(item.name, t),
        display(item.unit, t),
        base.need[i],
        base.served[i],
        pending.items[i],
      ),
    );
    add(
      "aid",
      t("Primeros auxilios", "First aid"),
      t("atenciones", "visits"),
      base.aid,
      base.treated,
      pending.visits,
    );
    // Care stores only the queue. A transfer removes someone from it at dispatch.
    if (center) {
      add(
        "patients",
        t("Traslado sanitario", "Patient transport"),
        t("personas", "people"),
        center.patients + pending.transfers,
        0,
        pending.transfers,
      );
      add(
        "displaced",
        t("Refugio", "Shelter"),
        t("plazas", "places"),
        center.displaced,
        0,
        0,
      );
    }
    const demand = summarize(lines);
    return { index, base, lines, demand };
  });
}
