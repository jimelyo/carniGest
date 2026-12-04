// Iconos vectoriales propios (trazo 24×24, estilo lineal coherente).
const PATHS = {
  home: ["M3 10.5 12 3l9 7.5", "M5 9.5V21h14V9.5", "M9 21v-6h6v6"],
  pos: ["M4 4h16v5H4z", "M4 9v11h16V9", "M8 14h8", "M8 17h5"],
  cash: ["M3 7h18v10H3z", "M3 10h18", "M7 15h3"],
  box: ["M12 3 3 7.5v9L12 21l9-4.5v-9L12 3z", "M3 7.5 12 12l9-4.5", "M12 12v9"],
  layers: ["M12 3 3 7.5l9 4.5 9-4.5L12 3z", "M3 12l9 4.5 9-4.5", "M3 16.5 12 21l9-4.5"],
  truck: ["M3 6h11v9H3z", "M14 10h4l3 3v2h-7z", "M7 18a2 2 0 1 0 0-4 2 2 0 0 0 0 4z", "M17 18a2 2 0 1 0 0-4 2 2 0 0 0 0 4z"],
  users: ["M16 20v-1.5A3.5 3.5 0 0 0 12.5 15h-5A3.5 3.5 0 0 0 4 18.5V20", "M10 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7z", "M20 20v-1.5a3.5 3.5 0 0 0-2.5-3.35", "M15.5 4.2a3.5 3.5 0 0 1 0 6.6"],
  receipt: ["M5 3h14v18l-3-2-2 2-2-2-2 2-2-2-3 2V3z", "M9 8h6", "M9 12h6", "M9 16h3"],
  chart: ["M4 20V4", "M4 20h16", "M8 16v-5", "M13 16V7", "M18 16v-8"],
  search: ["M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14z", "M20 20l-4-4"],
  settings: ["M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z", "M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1 1.55V21a2 2 0 1 1-4 0v-.09a1.7 1.7 0 0 0-1.11-1.55 1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.7 1.7 0 0 0 .34-1.87 1.7 1.7 0 0 0-1.55-1H3a2 2 0 1 1 0-4h.09a1.7 1.7 0 0 0 1.55-1.11 1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.7 1.7 0 0 0 1.87.34H9a1.7 1.7 0 0 0 1-1.55V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1 1.55 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0-.34 1.87V9a1.7 1.7 0 0 0 1.55 1H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.51 1z"],
  logout: ["M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4", "M16 17l5-5-5-5", "M21 12H9"],
  lock: ["M5 11h14v10H5z", "M8 11V7a4 4 0 0 1 8 0v4"],
  plus: ["M12 5v14", "M5 12h14"],
  minus: ["M5 12h14"],
  trash: ["M3 6h18", "M8 6V4h8v2", "M19 6l-1 14H6L5 6", "M10 11v6", "M14 11v6"],
  edit: ["M12 20h9", "M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"],
  check: ["M20 6 9 17l-5-5"],
  close: ["M18 6 6 18", "M6 6l12 12"],
  alert: ["M12 3 2 21h20L12 3z", "M12 9v5", "M12 18h.01"],
  info: ["M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z", "M12 11v5", "M12 8h.01"],
  printer: ["M6 9V3h12v6", "M6 18H4v-6h16v6h-2", "M6 14h12v7H6z"],
  download: ["M12 3v12", "M7 10l5 5 5-5", "M5 21h14"],
  upload: ["M12 21V9", "M7 14l5-5 5 5", "M5 3h14"],
  chevronLeft: ["M15 18l-6-6 6-6"],
  chevronRight: ["M9 18l6-6-6-6"],
  star: ["M12 3l2.8 5.7 6.2.9-4.5 4.4 1.1 6.2L12 17.3 6.4 20.2l1.1-6.2L3 9.6l6.2-.9z"],
  barcode: ["M3 5v14", "M6 5v14", "M9 5v10", "M12 5v14", "M15 5v10", "M18 5v14", "M21 5v14"],
  scale: ["M4 7h16", "M12 7v13", "M8 20h8", "M6 7l-3 6h6L6 7z", "M18 7l-3 6h6l-3-6z"],
  package: ["M3 8 12 3l9 5-9 5-9-5z", "M3 8v8l9 5 9-5V8", "M12 13v8"],
  euro: ["M17 5a7 7 0 1 0 0 14", "M4 10h9", "M4 14h9"],
  shield: ["M12 3 4 6v6c0 4.5 3.2 7.8 8 9 4.8-1.2 8-4.5 8-9V6l-8-3z"],
  database: ["M12 3c4.4 0 8 1.3 8 3s-3.6 3-8 3-8-1.3-8-3 3.6-3 8-3z", "M4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6", "M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"],
  clock: ["M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z", "M12 7v5l3 2"],
  filter: ["M3 5h18l-7 8v6l-4 2v-8L3 5z"],
  arrowRight: ["M5 12h14", "M13 6l6 6-6 6"],
  arrowDown: ["M12 5v14", "M6 13l6 6 6-6"],
  menu: ["M3 6h18", "M3 12h18", "M3 18h18"],
  fridge: ["M5 3h14v18H5z", "M5 10h14", "M8 6v2", "M8 13v3"],
  clipboard: ["M9 4h6v3H9z", "M7 5H5v16h14V5h-2", "M9 11h6", "M9 15h4"],
  user: ["M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8z", "M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1"],
  eye: ["M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7-10-7-10-7z", "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z"],
  wifiOff: ["M3 3l18 18", "M8.5 8.5A10 10 0 0 1 21 9", "M3 9a10 10 0 0 1 3-1.7", "M6.5 12.5A6 6 0 0 1 12 11", "M12 18h.01"],
};

const NS = "http://www.w3.org/2000/svg";

export function icon(name, size = 18, className = "") {
  const paths = PATHS[name] || PATHS.info;
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.7");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  if (className) svg.setAttribute("class", className);
  for (const d of paths) {
    const p = document.createElementNS(NS, "path");
    p.setAttribute("d", d);
    svg.appendChild(p);
  }
  return svg;
}

export function brandMark(size = 24) {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 32 32");
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("fill", "none");
  svg.setAttribute("aria-hidden", "true");
  const blade = document.createElementNS(NS, "path");
  blade.setAttribute("d", "M6 21 L19 9.5 L23.5 12 L11.5 23.5 L7.5 24 Z");
  blade.setAttribute("fill", "#f7f3e8");
  const handle = document.createElementNS(NS, "path");
  handle.setAttribute("d", "M19 9.5 L24 5.5 a2 2 0 0 1 3 3 L22.5 13 Z");
  handle.setAttribute("fill", "#1565c0");
  const accent = document.createElementNS(NS, "circle");
  accent.setAttribute("cx", "23.5");
  accent.setAttribute("cy", "7.5");
  accent.setAttribute("r", "1.4");
  accent.setAttribute("fill", "#c62828");
  svg.append(blade, handle, accent);
  return svg;
}
