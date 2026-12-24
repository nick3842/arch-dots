@define-color theme_bg_color {{panel}};
@define-color theme_base_color {{background}};
@define-color theme_fg_color {{foreground}};
@define-color theme_text_color {{foreground}};
@define-color theme_selected_bg_color {{selection_background}};
@define-color theme_selected_fg_color {{selection_foreground}};
@define-color borders {{muted}};
@define-color dots_accent {{accent}};
@define-color dots_hover {{selected}};
@define-color dots_secondary {{secondary}};

.background, .background:backdrop, dialog, headerbar, headerbar:backdrop,
toolbar, menubar, menubar:backdrop, statusbar, notebook > header, actionbar > revealer > box,
.sidebar, .sidebar .view, .sidebar list, popover > contents, tooltip {
  background: @theme_bg_color;
  color: @theme_fg_color;
  border-color: @borders;
  text-shadow: none;
}
.view, iconview, treeview.view, textview, textview text, list, notebook > stack,
.view:backdrop, iconview:backdrop, treeview.view:backdrop, textview text:backdrop,
entry, entry:backdrop, spinbutton, .path-bar, scrolledwindow > viewport {
  background-color: @theme_base_color;
  color: @theme_text_color;
  border-color: @borders;
}
headerbar, toolbar { box-shadow: none; padding: 5px; }
headerbar button, toolbar button, .linked button, button:not(.flat) {
  background: @theme_bg_color;
  color: @theme_fg_color;
  border-color: @borders;
  box-shadow: none;
  text-shadow: none;
}
button.flat { color: @theme_fg_color; }
button:hover, toolbar button:hover, headerbar button:hover, button:not(.flat):hover,
button:checked, button:not(.flat):checked, row:hover, .sidebar row:hover {
  background: @dots_hover;
  color: @dots_accent;
}
button:disabled, button:not(.flat):disabled { color: alpha(@theme_fg_color, 0.38); }
entry { border-radius: 9px; padding: 4px 9px; box-shadow: none; }
entry:focus { border-color: @dots_accent; }
.view:selected, treeview.view:selected, iconview:selected, row:selected,
.sidebar row:selected, selection, textview text selection, button.suggested-action,
scale trough highlight, progress, switch:checked,
.view:selected:backdrop, iconview:selected:backdrop, treeview.view:selected:backdrop {
  background: @theme_selected_bg_color;
  color: @theme_selected_fg_color;
  border-color: @theme_selected_bg_color;
  text-shadow: none;
}
button.destructive-action { background: {{color1}}; color: @theme_base_color; }
notebook > header > tabs > tab:checked { color: @dots_accent; box-shadow: inset 0 -2px @dots_accent; }
scale trough { background: @borders; }
scale slider { background: @dots_accent; border-color: @theme_base_color; }
separator, paned > separator { background: @borders; }
scrollbar, scrollbar trough { background: @theme_base_color; }
scrollbar slider { background: @borders; }
scrollbar slider:hover { background: @dots_accent; }
