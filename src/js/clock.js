// Reloj de la cabecera (hora local, formato 24 h).
export function initClock() {
  const el = document.getElementById("topbar-clock");
  if (!el) return;
  const render = () => {
    const now = new Date();
    el.textContent = now.toLocaleString("es-ES", {
      weekday: "short",
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
  };
  render();
  setInterval(render, 30000);
}
