// Ctrl+R sets an RX mark in the transmit boxes. The browser would reload the
// page on it, which ends the connection and loses the text. F5, Ctrl+Shift+R
// and the browser's own button still reload.
window.addEventListener(
    "keydown",
    (e) => {
        if (e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "r") {
            e.preventDefault();
        }
    },
    { capture: true },
);
