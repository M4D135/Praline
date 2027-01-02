"use strict";

const fr = {documentTitle: document.title};
document.querySelectorAll("[data-i18n]").forEach(el => { fr[el.dataset.i18n] = el.textContent; });
document.querySelectorAll("[data-i18n-aria]").forEach(el => { fr[el.dataset.i18nAria] = el.getAttribute("aria-label"); });
const STRINGS = {fr, en: {
  "documentTitle": "Download Praline 1.5.2 · 3D desktop cat",
  "tagline": "3D desktop cat · Version 1.5.2",
  "langGroup": "Choose language",
  "intro1": "Praline explores your window ledges, plays with the pointer and remembers your interactions. Learning happens on your computer.",
  "intro2": "Choose your system. All 90 cat profiles are included.",
  "downloadsHeading": "Downloads",
  "macTitle": "macOS",
  "macDesc": "Apple Silicon · macOS 14 or later · 629 MB",
  "macAction": "Download for Mac",
  "winTitle": "Windows",
  "winDesc": "Windows x64 · Direct3D 11 · 630 MB",
  "winAction": "Download for Windows",
  "checksTitle": "Verify the files",
  "checksDesc": "Check the SHA-256 checksum of your download.",
  "checksAction": "View checksums",
  "guidesHeading": "Installation guides",
  "macGuideSummary": "Install on Mac",
  "macStep1": "Unzip the archive and drag Praline.app into Applications.",
  "macStep2": "In Finder, press ⇧⌘G and open ~/Library/Application Support/. Create a Praline folder if needed.",
  "macStep3": "Drag the entire Ferro folder into Praline and open Praline.app.",
  "macStep4": "To update, quit Praline and replace the app and the Ferro subfolder. Keep the Praline folder containing your saves.",
  "winGuideSummary": "Install on Windows",
  "winStep1": "Unzip the archive. Keep Praline.exe and the Ferro folder together.",
  "winStep2": "Open Praline.exe.",
  "appLangNote": "Praline uses French or English based on your system language.",
  "footerNote": "Praline 1.5.2 · Source code on",
  "macNotice": "Ad hoc signature, no notarization. macOS may block the app.",
  "winNotice": "Experimental build. Not yet tested on a PC."
}};

function detectLang() {
  const requested = new URLSearchParams(location.search).get("lang");
  if (requested === "fr" || requested === "en") return requested;
  try {
    const saved = localStorage.getItem("praline-lang");
    if (saved === "fr" || saved === "en") return saved;
  } catch {}
  return /^fr(?:-|_|$)/i.test(navigator.language || "fr") ? "fr" : "en";
}

function applyLang(lang) {
  const dict = STRINGS[lang] || STRINGS.fr;
  document.documentElement.lang = lang;
  document.title = dict.documentTitle;
  document.querySelectorAll("[data-i18n]").forEach(function (el) {
    const key = el.dataset.i18n;
    if (dict[key]) el.textContent = dict[key];
  });
  document.querySelectorAll("[data-i18n-aria]").forEach(function (el) {
    const key = el.dataset.i18nAria;
    if (dict[key]) el.setAttribute("aria-label", dict[key]);
  });
  document.querySelectorAll("[data-lang]").forEach(function (button) {
    button.setAttribute("aria-pressed", String(button.getAttribute("data-lang") === lang));
  });
}

document.querySelectorAll("[data-lang]").forEach(function (button) {
  button.addEventListener("click", function () {
    const lang = button.getAttribute("data-lang");
    applyLang(lang);
    const url = new URL(location.href);
    url.searchParams.set("lang", lang);
    history.replaceState(null, "", url);
    try { localStorage.setItem("praline-lang", lang); } catch (error) {}
  });
});

applyLang(detectLang());
document.querySelector(".lang").hidden = false;
