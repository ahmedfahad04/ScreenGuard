// Thin wrapper around Tauri's internal IPC (no frontend bundler required).
window.sgInvoke = (command, args = {}) =>
  window.__TAURI_INTERNALS__.invoke(command, args);
