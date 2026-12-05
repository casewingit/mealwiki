export function formatKrw(amount: number): string {
  const rounded = Math.round(amount);
  return `${rounded.toLocaleString("ko-KR")}원`;
}

export function formatGrams(grams: number, unit = "g"): string {
  if (unit === "g" && grams >= 1000 && grams % 100 === 0) {
    return `${(grams / 1000).toFixed(grams % 1000 === 0 ? 0 : 1)}kg`;
  }
  return `${grams.toLocaleString("ko-KR")}${unit}`;
}

export function savingsMetaphor(savedKrw: number): string {
  if (savedKrw >= 45_000) {
    const chickens = Math.max(1, Math.floor(savedKrw / 22_000));
    return `치킨 약 ${chickens}마리 값 방어`;
  }
  if (savedKrw >= 9_000) {
    const coffees = Math.max(1, Math.floor(savedKrw / 4_500));
    return `아메리카노 약 ${coffees}잔 절약`;
  }
  if (savedKrw > 0) {
    return "알뜰 장보기 달성";
  }
  return "시간 절약 우선";
}

export function todayIso(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function currentMonthIso(): string {
  return todayIso().slice(0, 7);
}

export function mealSlotLabel(slot: string): string {
  switch (slot) {
    case "breakfast":
      return "아침";
    case "lunch":
      return "점심";
    case "dinner":
      return "저녁";
    case "prep":
      return "밀프랩 소분";
    default:
      return slot;
  }
}

export function cookModeLabel(mode: string): string {
  switch (mode) {
    case "mealprep":
      return "밀프랩";
    case "mealkit":
      return "밀키트";
    case "homecook":
      return "집밥";
    case "eatout":
      return "외식, 배달";
    default:
      return mode;
  }
}
