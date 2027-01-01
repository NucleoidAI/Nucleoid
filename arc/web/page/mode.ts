try {
  document.documentElement.dataset.mode =
    localStorage.getItem("arc-mode") === "terminal" ? "terminal" : "modern";
  document.documentElement.dataset.motion =
    localStorage.getItem("arc-motion") === "off" ? "off" : "on";
} catch {
  document.documentElement.dataset.mode = "modern";
  document.documentElement.dataset.motion = "on";
}
