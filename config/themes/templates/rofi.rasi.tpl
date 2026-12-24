configuration {
    modes: "drun";
    terminal: "tern";
    show-icons: true;
    icon-theme: "Papirus-Dark";
    drun-display-format: "{name}";
    drun-match-fields: "name,generic,keywords";
    display-drun: "Apps";
    matching: "fuzzy";
    sort: true;
    sorting-method: "fzf";
    dpi: 144;
}
* {
    font: "JetBrainsMono Nerd Font 12";
    background-color: transparent;
    background: {{background}};
    foreground: {{foreground}};
    lightbg: {{background}};
    lightfg: {{accent}};
    selected-normal-background: {{selection_background}};
    selected-normal-foreground: {{selection_foreground}};
    text-color: {{foreground}};
    spacing: 0;
}
window {
    width: 36%;
    background-color: {{background}};
    border: 2px;
    border-color: {{accent}};
    border-radius: 18px;
    padding: 20px;
}
mainbox { children: [ inputbar, message, listview ]; spacing: 12px; }
inputbar { children: [ prompt, entry ]; spacing: 16px; padding: 10px 12px 18px; border: 0 0 1px; border-color: {{muted}}; }
prompt { text-color: {{accent}}; }
entry { placeholder: "Type to search"; placeholder-color: {{color8}}; }
listview { lines: 8; fixed-height: false; spacing: 4px; border: 0; scrollbar: false; }
element { padding: 9px 12px; border-radius: 9px; spacing: 14px; }
element-icon { size: 1.25em; vertical-align: 0.5; }
element-text { vertical-align: 0.5; text-color: inherit; }
