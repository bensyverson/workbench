// Injected into the page by run.js: every tab pane of a workbench's layout is shown, so `sleepy contrast`, which skips
// hidden text, measures the views behind tabs too.
document.addEventListener("DOMContentLoaded", () => {
  const style = document.createElement("style");
  style.textContent = ".view-pane[hidden] { display: block !important; }";
  document.documentElement.append(style);
});
