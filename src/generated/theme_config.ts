// 由 scripts/extract_legacy.mjs 从旧版 v0.1.124 主题样式表机械抽取
export const THEME_PALETTE: Record<string, Record<string, string>> = {
  "dark": {
    "accent": "#4a90d9",
    "accentDeep": "#3a7bc8",
    "fgMain": "#e0e0e0",
    "bgMain": "#2b2b2b",
    "danger": "#c0392b",
    "dangerDeep": "#a93226",
    "success": "#27ae60",
    "successDeep": "#1e8449",
    "info": "#2980b9",
    "infoDeep": "#1a5f8a",
    "orange": "#e67e22",
    "orangeDeep": "#b8651a"
  },
  "light": {
    "accent": "#486380",
    "fgMain": "#3A3730",
    "bgMain": "#F7F3E9",
    "border": "#D9D2C4",
    "btnBg": "#E3DDCD",
    "btnHover": "#D8D0BC",
    "danger": "#c0392b",
    "dangerDeep": "#a93226",
    "success": "#27ae60",
    "successDeep": "#1e8449",
    "info": "#2980b9",
    "infoDeep": "#1a5f8a",
    "orange": "#e67e22",
    "orangeDeep": "#b8651a"
  }
};

export const STYLE_CONFIG: Record<string, { dark: string; light: string }> = {
  "": {
    "dark": "background:{bgMain};color:{fgMain}",
    "light": "background:{bgMain};color:{fgMain}"
  },
  "button": {
    "dark": "background:#444;border-color:#555;color:{fgMain}",
    "light": "background:{btnBg};border:1px solid {border};color:{fgMain}"
  },
  "button:hover": {
    "dark": "background:#5a5a5a;border-color:#777",
    "light": "background:{btnHover}"
  },
  "button:active": {
    "dark": "background:#666",
    "light": "background:#ccc"
  },
  "button.primary": {
    "dark": "background:{accent};color:#fff;border-color:{accentDeep}",
    "light": "background:{accent};border-color:#3C5169;color:#fff"
  },
  "button.primary:hover": {
    "dark": "background:{accentDeep}",
    "light": "background:#3C5169"
  },
  "button.danger": {
    "dark": "background:{danger};color:#fff;border-color:{dangerDeep}",
    "light": "background:#A84A38;color:#fff;border-color:#8B3D2F"
  },
  "button.danger:hover": {
    "dark": "background:{dangerDeep}",
    "light": "background:#8B3D2F"
  },
  "#topbar": {
    "dark": "background:#1e3a5f;border-bottom-color:#152b47",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:#2F2C26"
  },
  "#topbar .title": {
    "dark": "color:#fff;text-shadow:0 1px 2px rgba(0,0,0,.5)",
    "light": "color:#2F2C26;text-shadow:none"
  },
  "#topbar button": {
    "dark": "background:rgba(255,255,255,.15);border-color:rgba(255,255,255,.3);color:#fff",
    "light": "background:{btnBg};border:1px solid {border};color:{fgMain}"
  },
  "#topbar button:hover": {
    "dark": "background:rgba(255,255,255,.25)",
    "light": "background:{btnHover}"
  },
  "#topbar button.primary": {
    "dark": "background:{accent};color:#fff;border-color:{accentDeep}",
    "light": "background:{accent};color:#fff;border-color:#3C5169"
  },
  "#topbar button.primary:hover": {
    "dark": "background:{accentDeep}",
    "light": "background:#3C5169"
  },
  ".top-help": {
    "dark": "background:rgba(74,144,217,.3);border-color:rgba(74,144,217,.5);color:#7ec8ff",
    "light": "background:{btnBg};border:1px solid {border};color:{accent}"
  },
  ".top-help:hover": {
    "dark": "background:rgba(74,144,217,.5)",
    "light": "background:{btnHover}"
  },
  "#topbar .top-shortcut": {
    "dark": "color:#b8c4d0",
    "light": "color:#807A6E"
  },
  "#settingsbar": {
    "dark": "background:#333;border-bottom-color:#444;color:#ccc",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:{fgMain}"
  },
  "#settingsbar label": {
    "dark": "color:#ccc",
    "light": "color:{fgMain}"
  },
  "#settingsbar label:hover": {
    "dark": "color:#fff",
    "light": "color:#2F2C26"
  },
  "#settingsbar .set-group": {
    "dark": "border-color:#3d3d3d;background:rgba(255,255,255,.02)",
    "light": "background:#F1ECE0;border:1px solid {border};color:{fgMain}"
  },
  "#settingsbar .set-group label": {
    "dark": "border-right-color:rgba(255,255,255,.15)",
    "light": "border-right-color:rgba(0,0,0,.12)"
  },
  "#settingsbar .sep": {
    "dark": "background:#555",
    "light": "background:{border}"
  },
  ".settingsbar .help-btn,#settingsbar .help-btn": {
    "dark": "background:rgba(74,144,217,.3);border-color:rgba(74,144,217,.5);color:#7ec8ff",
    "light": "background:{btnBg};border-color:{border};color:{accent}"
  },
  ".settingsbar .help-btn:hover,#settingsbar .help-btn:hover": {
    "dark": "background:rgba(74,144,217,.5)",
    "light": "background:{btnHover}"
  },
  "#advSettings label": {
    "dark": "border-right-color:rgba(255,255,255,.15)",
    "light": "border-right-color:rgba(0,0,0,.12)"
  },
  ".mode-btn": {
    "dark": "border-color:#4a4a4a;background:#333;color:#ccc",
    "light": "background:#fff;color:{fgMain};border-color:#ccc"
  },
  ".mode-btn:hover": {
    "dark": "background:#3d3d3d;color:#fff",
    "light": "background:#e8f0fe;color:#333"
  },
  ".mode-btn[data-mode=\"simple\"]:hover": {
    "dark": "background:{success};border-color:{successDeep};color:#fff",
    "light": "background:#2ecc71;border-color:{success};color:#fff"
  },
  ".mode-btn[data-mode=\"normal\"]:hover": {
    "dark": "background:{info};border-color:{infoDeep};color:#fff",
    "light": "background:#3498db;border-color:{info};color:#fff"
  },
  ".mode-btn[data-mode=\"advanced\"]:hover": {
    "dark": "background:{orange};border-color:{orangeDeep};color:#fff",
    "light": "background:#f39c12;border-color:{orange};color:#fff"
  },
  "#topbar .mode-bar .mode-btn.active": {
    "dark": "background:{accent};border-color:{accentDeep};color:#fff;font-weight:bold",
    "light": "background:#4a90d9;color:#fff;border-color:#3a7bc8"
  },
  "#topbar .mode-bar .mode-btn[data-mode=\"simple\"].active": {
    "dark": "background:{success};border-color:{successDeep};color:#fff",
    "light": "background:#2ecc71;border-color:{success};color:#fff"
  },
  "#topbar .mode-bar .mode-btn[data-mode=\"normal\"].active": {
    "dark": "background:{info};border-color:{infoDeep};color:#fff",
    "light": "background:#3498db;border-color:{info};color:#fff"
  },
  "#topbar .mode-bar .mode-btn[data-mode=\"advanced\"].active": {
    "dark": "background:{orange};border-color:{orangeDeep};color:#fff",
    "light": "background:#f39c12;border-color:{orange};color:#fff"
  },
  "#mainbody": {
    "dark": "",
    "light": "background:{bgMain}"
  },
  "#leftpanel": {
    "dark": "background:#3a3a3a;border-right-color:#4a4a4a",
    "light": "background:{bgMain};border-right:1px solid {border}"
  },
  ".panel-header-bar": {
    "dark": "background:#2d2d2d;border-bottom-color:#4a4a4a;color:{fgMain}",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:#2F2C26"
  },
  ".panel-header-bar .title,.panel-header-bar h2": {
    "dark": "",
    "light": "color:#2F2C26"
  },
  ".dir-tag": {
    "dark": "background:#2a4a6a;border-color:#3a6a9a;color:#cce4ff",
    "light": "background:#F1ECE0;border:1px solid {border};color:{accent}"
  },
  ".dir-tag .close-x": {
    "dark": "color:#ff6b6b",
    "light": "color:#A84A38"
  },
  ".dir-tag .close-x:hover": {
    "dark": "color:#ff9999",
    "light": "color:{danger}"
  },
  ".sym-panel": {
    "dark": "background:#333;border-top-color:#4a4a4a",
    "light": "background:{bgMain};border-top:1px solid {border};color:{fgMain}"
  },
  ".sym-resizer": {
    "dark": "background:#3d3d3d;border-bottom-color:#555",
    "light": "background:#EBE5D7;border-bottom:1px solid {border}"
  },
  ".sym-resizer:hover,.sym-resizer.dragging": {
    "dark": "background:{accent}",
    "light": "background:{accent}"
  },
  ".sym-header": {
    "dark": "background:#2d2d2d;border-bottom-color:#4a4a4a;color:{fgMain}",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:#2F2C26"
  },
  ".sym-toolbar": {
    "dark": "color:#888;border-bottom-color:#3a3a3a",
    "light": "color:{fgMain};border-bottom:1px solid {border}"
  },
  ".sym-toolbar .sym-count": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  ".sym-list::-webkit-scrollbar-thumb": {
    "dark": "background:#555",
    "light": "background:{border}"
  },
  ".sym-chip": {
    "dark": "background:#2a4a6a;border-color:#3a6a9a;color:#cce4ff",
    "light": "background:#E8F0FE;border-color:{accent};color:#333"
  },
  ".sym-chip .sym-remove": {
    "dark": "color:#ff6b6b",
    "light": "color:#A84A38"
  },
  ".sym-chip .sym-remove:hover": {
    "dark": "color:#ff9999",
    "light": "color:{danger}"
  },
  ".sym-add-row": {
    "dark": "background:#2d2d2d;border-top-color:#4a4a4a",
    "light": "background:#EBE5D7;border-top:1px solid {border}"
  },
  ".sym-add-row input[type=text]": {
    "dark": "background:#2a2a2a;color:{fgMain};border-color:#555",
    "light": "background:{bgMain};color:{fgMain};border:1px solid {border}"
  },
  ".sym-add-row input[type=text]:focus": {
    "dark": "border-color:{accent}",
    "light": "border-color:{accent}"
  },
  "#middlepanel": {
    "dark": "background:#3a3a3a",
    "light": "background:{bgMain}"
  },
  ".middle-toolbar": {
    "dark": "background:#2d2d2d;border-bottom-color:#4a4a4a;color:#ccc",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:#2F2C26"
  },
  ".middle-toolbar button": {
    "dark": "",
    "light": "background:{btnBg};border:1px solid {border};color:{fgMain}"
  },
  ".middle-toolbar button:hover": {
    "dark": "",
    "light": "background:{btnHover}"
  },
  ".middle-toolbar label.tb-chk": {
    "dark": "color:#ccc",
    "light": "color:{fgMain}"
  },
  ".vlist-container": {
    "dark": "background:#353535",
    "light": "background:{bgMain};border:1px solid {border}"
  },
  "#rightpanel": {
    "dark": "background:#3a3a3a;border-left-color:#4a4a4a",
    "light": "background:{bgMain};border-left:1px solid {border}"
  },
  ".vsplitter": {
    "dark": "background:#2a2a2a;border-left-color:#1a1a1a;border-right-color:#1a1a1a",
    "light": "background:#EBE5D7;border-left:1px solid {border};border-right:1px solid {border}"
  },
  ".vsplitter:hover": {
    "dark": "background:{accent}",
    "light": "background:{accent}"
  },
  ".pane-title": {
    "dark": "background:#2d2d2d;border-bottom-color:#4a4a4a;color:#ccc",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:#2F2C26"
  },
  ".pane-title button": {
    "dark": "",
    "light": "background:{btnBg};border:1px solid {border};color:{fgMain}"
  },
  ".pane-btn": {
    "dark": "color:{fgMain};background:#3a3a3a;border-color:#555",
    "light": "color:{fgMain};background:{btnBg};border:1px solid {border}"
  },
  ".pane-btn:hover": {
    "dark": "background:{accent};border-color:{accent};color:#fff",
    "light": "background:{btnHover}"
  },
  ".pane-body": {
    "dark": "background:#2e2e2e;color:#d0d0d0",
    "light": "background:{bgMain};color:{fgMain}"
  },
  ".pane-body .head": {
    "dark": "",
    "light": "border-bottom:1px solid {border}"
  },
  ".pane-body .ts": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  ".pane-body .line-body": {
    "dark": "",
    "light": "background:#F1ECE0;border:1px solid {border};color:{fgMain}"
  },
  ".pane-body .line-no": {
    "dark": "",
    "light": "background:#EBE5D7;color:{accent};border-right:1px solid {border}"
  },
  ".pane-body .diff-add": {
    "dark": "background:#2d5a2d;color:#aaffaa",
    "light": "background:#DCE7D2;color:#3F6B2F"
  },
  ".pane-body .diff-del": {
    "dark": "background:#5a2d2d;color:#ffaaaa;text-decoration:line-through",
    "light": "background:#F0D9D2;color:#A84A38"
  },
  ".pane-body .chadd": {
    "dark": "background:#3f8f3f;color:#eaffea",
    "light": "background:#A8D4A8;color:#1E4D1E"
  },
  ".pane-body .chdel": {
    "dark": "background:#a04040;color:#ffecec;text-decoration:line-through",
    "light": "background:#D4A0A0;color:#6B2020"
  },
  ".pane-body .sub-line.has-diff": {
    "dark": "border-left-color:#d0a020",
    "light": "border-left-color:#D4A020"
  },
  ".pane-body .sub-line.diff-current": {
    "dark": "outline-color:#ffcc00;background:#4a4326",
    "light": "outline-color:#cc9900;background:#FFF3CC"
  },
  ".pane-body .sub-line.health-time": {
    "dark": "border-left-color:#e05656;background:#3a1c1c",
    "light": "border-left-color:#E05656;background:#FDE8E8"
  },
  ".pane-body .sub-line.health-seq": {
    "dark": "border-left-color:#e0c020;background:#3a3418",
    "light": "border-left-color:#CCA520;background:#FCF6DC"
  },
  ".pane-body .sub-line.health-empty": {
    "dark": "border-left-color:#888;background:#2a2a2a",
    "light": "border-left-color:#CCC;background:#F5F5F5"
  },
  ".pane-body .rev-btn": {
    "dark": "background:#2b2f3a;color:#ccc;border-color:#555",
    "light": "background:#EBE5D7;color:{fgMain};border:1px solid {border}"
  },
  ".pane-body .rev-btn:hover": {
    "dark": "border-color:#888;color:#fff",
    "light": "border-color:#AAA;color:#2F2C26"
  },
  ".pane-body .rev-btn.on.approve": {
    "dark": "background:#2d5a2d;color:#aaffaa;border-color:#3f8f3f",
    "light": "background:#A8D4A8;color:#1E4D1E;border-color:#4A9C4A"
  },
  ".pane-body .rev-btn.on.reject": {
    "dark": "background:#5a2d2d;color:#ffaaaa;border-color:#a04040",
    "light": "background:#F0D9D2;color:#A84A38;border-color:#C06050"
  },
  ".adv-toggle": {
    "dark": "background:#3a3f4b;color:#cdd3e0;border-color:#556",
    "light": "background:{btnBg};color:{fgMain};border:1px solid {border}"
  },
  ".adv-toggle:hover": {
    "dark": "background:#464c5a",
    "light": "background:{btnHover}"
  },
  ".vlist-item": {
    "dark": "border-bottom-color:#3a3a3a;color:#d0d0d0",
    "light": "background:{bgMain};border-bottom:1px solid {border};color:{fgMain}"
  },
  ".vlist-item:hover": {
    "dark": "background:#444",
    "light": "background:#EFE9DB"
  },
  ".vlist-item.selected": {
    "dark": "background:#2a4a6a;color:#fff",
    "light": "background:#E8E2D0;color:#2C2A25"
  },
  ".vlist-item .fdir": {
    "dark": "color:#999",
    "light": "color:#807A6E"
  },
  ".vlist-item .fsize": {
    "dark": "color:#888",
    "light": "color:#807A6E"
  },
  ".vlist-item .fmtime": {
    "dark": "color:#888",
    "light": "color:#807A6E"
  },
  ".group-header": {
    "dark": "background:#2d2d2d;border-bottom-color:#4a4a4a;color:#7ec8ff",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:{accent}"
  },
  ".fl-filterbar": {
    "dark": "background:#262626;border-bottom-color:#3a3a3a",
    "light": "background:#EBE5D7;border-bottom:1px solid {border}"
  },
  ".fl-filterbar #flSearch": {
    "dark": "background:#1f1f1f;color:{fgMain};border-color:#555",
    "light": "background:{bgMain};color:{fgMain};border:1px solid {border}"
  },
  ".fl-filterbar #flSearch:focus": {
    "dark": "border-color:{accent}",
    "light": "border-color:{accent}"
  },
  ".fl-btn": {
    "dark": "background:#333;border-color:#4a4a4a;color:#ccc",
    "light": "background:{btnBg};border:1px solid {border};color:{fgMain}"
  },
  ".fl-btn:hover": {
    "dark": "background:#3d3d3d;color:#fff",
    "light": "background:{btnHover}"
  },
  ".fl-btn.active": {
    "dark": "background:#2a4a6a;border-color:{accent};color:#fff",
    "light": "background:{accent};color:#fff;border-color:#3C5169"
  },
  ".fl-colheader": {
    "dark": "background:{bgMain};border-bottom-color:#333;color:#9ab",
    "light": "background:#EBE5D7;border-bottom:1px solid {border};color:#2F2C26"
  },
  ".fl-colheader span": {
    "dark": "",
    "light": "color:#2F2C26"
  },
  ".fl-colheader .fdir": {
    "dark": "color:#9aa",
    "light": "color:#807A6E"
  },
  ".fl-colheader .fsize,.fl-colheader .fmtime": {
    "dark": "color:#888",
    "light": "color:#807A6E"
  },
  ".col-sort.active": {
    "dark": "color:{accent};font-weight:bold",
    "light": "color:{accent};font-weight:bold"
  },
  ".fl-colheader .col-resizer:hover": {
    "dark": "background:{accent}",
    "light": "background:{accent}"
  },
  "#bottombar": {
    "dark": "background:#1a1a1a;color:#aaa;border-top-color:#333",
    "light": "background:#F1ECE0;color:#5C574C;border-top:1px solid {border}"
  },
  "#bottombar .toast": {
    "dark": "color:#ffeb3b",
    "light": "color:#B8860B"
  },
  "#logpanel": {
    "dark": "background:#1e1e1e;color:#d4d4d4;border-top-color:#333",
    "light": "background:{bgMain};border:1px solid {border};color:{fgMain}"
  },
  "#logpanel .log-header": {
    "dark": "background:#252525;color:#ccc",
    "light": "background:#EBE5D7;color:#2F2C26"
  },
  "#logpanel .log-header button": {
    "dark": "background:#3a3a3a;color:#ccc;border-color:#4a4a4a",
    "light": "background:{btnBg};color:{fgMain};border:1px solid {border}"
  },
  "#logpanel .log-header button:hover": {
    "dark": "background:#4a4a4a",
    "light": "background:{btnHover}"
  },
  "#logpanel .log-body": {
    "dark": "background:#1a1a1a",
    "light": "background:{bgMain}"
  },
  ".log-entry:hover": {
    "dark": "background:#2a2a2a",
    "light": "background:#EFE9DB"
  },
  ".log-entry.selected": {
    "dark": "background:#1e3a5f",
    "light": "background:#E8E2D0;color:#2C2A25"
  },
  ".log-entry .log-chk": {
    "dark": "color:#888",
    "light": "color:#807A6E"
  },
  ".log-entry.selected .log-chk": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  ".log-info": {
    "dark": "color:#9cdcfe",
    "light": "color:{accent}"
  },
  ".log-warn": {
    "dark": "color:#ce9178",
    "light": "color:#A84A38"
  },
  ".log-error": {
    "dark": "color:#f44747",
    "light": "color:#A84A38"
  },
  ".log-success": {
    "dark": "color:#6a9955",
    "light": "color:#3F6B2F"
  },
  ".log-debug": {
    "dark": "color:#888",
    "light": "color:#807A6E"
  },
  "#ctxmenu": {
    "dark": "background:#3a3a3a;border-color:#555;box-shadow:2px 2px 8px rgba(0,0,0,.5)",
    "light": "background:#F1ECE0;border:1px solid {border};color:{fgMain};box-shadow:0 4px 16px rgba(90,80,60,0.25)"
  },
  ".ctx-item": {
    "dark": "color:{fgMain}",
    "light": "color:{fgMain}"
  },
  ".ctx-item:hover": {
    "dark": "background:{accent};color:#fff",
    "light": "background:#E8E2D0;color:#2C2A25"
  },
  ".ctx-item.disabled": {
    "dark": "color:#666",
    "light": "color:#AAA"
  },
  ".ctx-sep": {
    "dark": "background:#4a4a4a",
    "light": "background:{border}"
  },
  "#modalOverlay": {
    "dark": "background:rgba(0,0,0,.6)",
    "light": "background:rgba(60,52,40,0.38)"
  },
  "#modalOverlay .modal": {
    "dark": "background:#3a3a3a;border-color:#555",
    "light": "background:{bgMain};border:1px solid {border};color:{fgMain}"
  },
  "#modalOverlay .modal-header": {
    "dark": "background:#1e3a5f;color:#fff",
    "light": "background:{accent};color:#fff"
  },
  "#modalOverlay .modal-body": {
    "dark": "color:{fgMain};background:#3a3a3a",
    "light": "background:{bgMain};color:{fgMain}"
  },
  "#modalOverlay .modal-footer": {
    "dark": "background:#2d2d2d",
    "light": "background:#EBE5D7"
  },
  "#modalOverlay .modal-footer button": {
    "dark": "color:{fgMain}",
    "light": "color:{fgMain}"
  },
  "#helpOverlay": {
    "dark": "background:rgba(0,0,0,.6)",
    "light": "background:rgba(60,52,40,0.38)"
  },
  "#helpOverlay .modal": {
    "dark": "background:#3a3a3a;border-color:#555",
    "light": "background:{bgMain};border:1px solid {border}"
  },
  "#helpOverlay .modal-header": {
    "dark": "background:#1e3a5f;color:#fff",
    "light": "background:{accent};color:#fff"
  },
  "#helpOverlay .modal-header .help-detail-btn": {
    "dark": "background:rgba(255,255,255,.15);border-color:rgba(255,255,255,.35);color:#fff",
    "light": "background:{btnBg};border:1px solid {border};color:{accent}"
  },
  "#helpOverlay .modal-header .help-detail-btn:hover": {
    "dark": "background:rgba(255,255,255,.32)",
    "light": "background:{btnHover}"
  },
  "#helpOverlay .modal-body": {
    "dark": "color:{fgMain};background:#3a3a3a",
    "light": "color:{fgMain};background:{bgMain}"
  },
  "#helpOverlay .help-searchbar": {
    "dark": "background:#2d2d2d;border-bottom-color:#4a4a4a",
    "light": "background:#EBE5D7;border-bottom:1px solid {border}"
  },
  "#helpOverlay .help-searchbar .help-search-icon": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  "#helpOverlay .help-searchbar input": {
    "dark": "background:#1f1f1f;color:#fff;border-color:#5a5a5a",
    "light": "background:{bgMain};color:{fgMain};border:1px solid {border}"
  },
  "#helpOverlay .help-searchbar input:focus": {
    "dark": "border-color:{accent};background:#262626",
    "light": "border-color:{accent}"
  },
  "#helpOverlay .help-searchbar .help-search-count": {
    "dark": "color:#9fb6cc",
    "light": "color:#807A6E"
  },
  "#helpOverlay .help-searchbar .help-search-clear": {
    "dark": "background:#444;border-color:#555;color:#ccc",
    "light": "background:{btnBg};border:1px solid {border};color:{fgMain}"
  },
  "#helpOverlay .help-searchbar .help-search-clear:hover": {
    "dark": "background:#5a5a5a;color:#fff",
    "light": "background:{btnHover}"
  },
  "#helpOverlay .modal-body mark.help-hl": {
    "dark": "background:#ffd54a;color:#222",
    "light": "background:#FFE066;color:#222"
  },
  "#helpOverlay .modal-body .help-src-tag": {
    "dark": "color:#7ec8ff;border-color:#3a6a9a",
    "light": "color:{accent};border-color:{accent}"
  },
  "#helpOverlay .modal-body h3": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  "#helpOverlay .modal-body code": {
    "dark": "background:#2a2a2a;color:#aaffaa",
    "light": "background:#F0F0F0;color:#2E6B2E"
  },
  "#helpOverlay .modal-body kbd": {
    "dark": "background:#555;border-color:#777;color:#fff",
    "light": "background:#E8E8E8;border-color:#BBB;color:#333"
  },
  "#helpOverlay .modal-footer": {
    "dark": "background:#2d2d2d",
    "light": "background:#EBE5D7"
  },
  "#helpOverlay .modal-footer button": {
    "dark": "color:{fgMain}",
    "light": "color:{fgMain}"
  },
  "#helpOverlay .help-resizer": {
    "dark": "color:#888",
    "light": "color:#807A6E"
  },
  "#helpOverlay .help-resizer:hover": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  "#progressContainer": {
    "dark": "background:#3a3a3a;border-color:{accent};color:{fgMain}",
    "light": "background:{bgMain};border:1px solid {accent};color:{fgMain}"
  },
  ".prog-title": {
    "dark": "color:#fff",
    "light": "color:#2F2C26"
  },
  ".prog-bar-bg": {
    "dark": "background:#2a2a2a",
    "light": "background:#E8E2D0"
  },
  ".prog-bar-fill": {
    "dark": "background:{accent}",
    "light": "background:{accent}"
  },
  ".prog-info": {
    "dark": "color:#999",
    "light": "color:#807A6E"
  },
  ".prog-eta": {
    "dark": "color:#4ec9b0",
    "light": "color:#2E8B57"
  },
  "mark.pv-search-hl": {
    "dark": "background:#5a4b00;color:#ffe680",
    "light": "background:#B8A030;color:#FFF"
  },
  "mark.pv-search-cur": {
    "dark": "background:#c8a000;color:#000",
    "light": "background:#CC9900;color:#000"
  },
  ".pv-mark": {
    "dark": "background:#8a6d1a;color:#fff",
    "light": "background:#D4A020;color:#FFF"
  },
  ".pv-mark.cur": {
    "dark": "background:#d29922;color:#000",
    "light": "background:#E8B820;color:#000"
  },
  ".empty-hint": {
    "dark": "color:#777",
    "light": "color:#807A6E"
  },
  "#fileVList:focus": {
    "dark": "outline-color:#58a6ff",
    "light": "outline-color:{accent}"
  },
  ".vlist-item.kb-cursor": {
    "dark": "outline-color:#7aa2ff",
    "light": "outline-color:{accent}"
  },
  ".enc-warn": {
    "dark": "color:#ffcc33",
    "light": "color:#B8860B"
  },
  "#leftpanel.drag-over": {
    "dark": "background:#2a4a6a;border-color:{accent}",
    "light": "background:#D0E8F0;border-color:{accent}"
  },
  "#dropOverlay": {
    "dark": "background:rgba(20,40,70,.85)",
    "light": "rgba(200,220,240,.85)"
  },
  "#dropOverlay .drop-overlay-inner": {
    "dark": "color:#7ec8ff",
    "light": "color:{accent}"
  },
  "::-webkit-scrollbar-thumb": {
    "dark": "background:#555",
    "light": "background:{border}"
  },
  "::-webkit-scrollbar-track": {
    "dark": "",
    "light": "background:#EBE5D7"
  },
  "select,input[type=text]": {
    "dark": "background:#2a2a2a;color:{fgMain};border:1px solid #555",
    "light": "background:{bgMain};color:{fgMain};border:1px solid {border}"
  },
  ".panel": {
    "dark": "",
    "light": "background:{bgMain};border:1px solid {border}"
  },
  "#leftpanel,#middlepanel,#rightpanel": {
    "dark": "",
    "light": "background:{bgMain}"
  },
  ".grp-toggle": {
    "dark": "",
    "light": "color:{accent}"
  },
  ".fl-fmts": {
    "dark": "",
    "light": "color:{fgMain}"
  },
  ".fl-fmt": {
    "dark": "",
    "light": "color:{fgMain}"
  }
};
