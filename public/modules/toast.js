/**
 * toast.js
 * Shared iziToast defaults.
 */
/* global iziToast */

const MAX_TOASTS = 2;
let openToasts = [];

iziToast.settings({
  position: "topCenter",
  transitionIn: "fadeInDown",
  transitionOut: "fadeOutUp",
  transitionInMobile: "fadeInDown",
  transitionOutMobile: "fadeOutUp",
  onOpening: (instance, toast) => {
    if (instance.position == "center") return;
    openToasts = openToasts.filter((t) => t != toast && document.body.contains(t));
    openToasts.push(toast);
    while (openToasts.length > MAX_TOASTS) iziToast.hide({}, openToasts.shift());
  },
  onClosing: (instance, toast) => {
    openToasts = openToasts.filter((t) => t != toast);
  },
});
