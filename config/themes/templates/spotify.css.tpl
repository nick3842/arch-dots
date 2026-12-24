/* Spotify's Encore components inherit these color roles from the page. */
:root, .encore-dark-theme {
  --background-base: {{panel}} !important;
  --background-highlight: {{pending}} !important;
  --background-press: {{background}} !important;
  --background-elevated-base: color-mix(in srgb, {{panel}}, {{foreground}} 6%) !important;
  --background-elevated-highlight: {{selected}} !important;
  --background-elevated-press: {{panel}} !important;
  --background-tinted-base: color-mix(in srgb, {{accent}} 10%, transparent) !important;
  --background-tinted-highlight: color-mix(in srgb, {{accent}} 18%, transparent) !important;
  --background-tinted-press: color-mix(in srgb, {{accent}} 24%, transparent) !important;
  --text-base: {{foreground}} !important;
  --text-subdued: {{secondary}} !important;
  --text-bright-accent: {{accent}} !important;
  --essential-base: {{foreground}} !important;
  --essential-subdued: {{faint}} !important;
  --essential-bright-accent: {{accent}} !important;
  --decorative-base: {{foreground}} !important;
  --decorative-subdued: {{selected}} !important;
}

.encore-bright-accent-set, .encore-inverted-light-set {
  --background-base: {{accent}} !important;
  --background-highlight: color-mix(in srgb, {{accent}}, {{foreground}} 20%) !important;
  --background-press: color-mix(in srgb, {{accent}}, {{background}} 15%) !important;
  --text-base: {{background}} !important;
  --essential-base: {{background}} !important;
}

/* The frame and page gradients don't consistently use Encore roles. */
.Root > :has(> #global-nav-bar), #global-nav-bar, #Desktop_LeftSidebar_Id,
:has(> [data-testid="now-playing-bar"]), [data-testid="now-playing-bar"] {
  background-color: {{background}} !important;
}

#main-view main > div > [style*="background-color"]:has(+ [data-testid="home-page"]) {
  background: linear-gradient({{selected}}, {{panel}}) !important;
}

[data-testid="signup-bar"] {
  background: linear-gradient(100deg, {{selected}}, {{panel}}) !important;
}

::selection {
  background: {{selection_background}};
  color: {{selection_foreground}};
}

/* Spotify's 800 × 600 body otherwise puts the transport below a short tile.
   Let its existing grid and scroll panes share the actual viewport. */
html, body, #main, .Root {
  min-inline-size: 0 !important;
  min-block-size: 0 !important;
  background-color: {{background}} !important;
}
body { height: 100dvh !important; }
.Root :has(> #main-view) {
  background-color: {{background}} !important;
}
#main-view, #Desktop_LeftSidebar_Id {
  border-radius: 14px !important;
  min-block-size: 0 !important;
}
#main-view {
  background: linear-gradient(155deg, {{pending}}, {{background}} 70%) !important;
}
#global-nav-bar [role="search"] input {
  background-color: {{panel}} !important;
  color: {{foreground}} !important;
}
#global-nav-bar [role="search"] input:focus {
  box-shadow: inset 0 0 0 2px {{accent}} !important;
}
[data-testid="now-playing-bar"] {
  min-width: 0 !important;
  color: {{foreground}} !important;
  background: linear-gradient(108deg, {{selected}}, {{panel}} 42%, {{pending}}) !important;
  border-radius: 14px;
  box-shadow: inset 0 0 0 1px color-mix(in srgb, {{accent}} 20%, transparent);
  --text-bright-accent: {{accent}} !important;
}
[data-testid="desktop-next-now-playing-bar"] {
  background-color: transparent !important;
  --npb-shared-background: transparent !important;
  --npb-shared-border-radius: 14px !important;
}
[data-testid="now-playing-bar"] [data-testid="cover-art-container"] {
  flex-shrink: 0;
  border-radius: 9px;
  box-shadow: 0 3px 10px rgb(0 0 0 / 25%);
}
[data-testid="now-playing-widget-v2"] [data-testid="context-item-info-title"],
[data-testid="now-playing-widget-v2"] [data-testid="context-item-info-title"] a {
  color: {{foreground}} !important;
  font-weight: 700;
}
[data-testid="now-playing-widget-v2-byline"], [data-testid="now-playing-widget-v2-byline"] a {
  color: {{secondary}} !important;
}
[data-testid="now-playing-bar"] [data-testid="control-button-playpause"] {
  background: {{accent}} !important;
  color: {{background}} !important;
  border-radius: 50%;
}
[data-testid="now-playing-bar"] :is([data-testid="progress-bar"], [data-npb-visual-layer] > [dir="ltr"]) {
  --progress-bar-active-fg-color: {{accent}} !important;
  --progress-bar-bg-color: {{muted}} !important;
}
[data-testid="now-playing-bar"] :focus-visible {
  outline: 2px solid {{accent}} !important;
  outline-offset: 2px;
}

@media (max-width: 960px), (max-height: 600px) {
  .Root { --panel-gap: 6px !important; }
  #main-view { min-inline-size: 0 !important; }
  /* The standard player and Spotify's newer compact player have different
     control trees. Resize only the standard three-column row. */
  [data-testid="now-playing-bar"] [data-npb-layer]:has(> [data-npb-secondary] > [data-testid="player-controls"]) {
    padding-inline: 4px 8px;
    column-gap: 8px;
  }
  [data-npb-layer]:has(> [data-npb-secondary] > [data-testid="player-controls"]) > :first-child {
    flex: 1 1 31%;
    min-width: 0;
  }
  [data-npb-layer] > [data-npb-secondary]:has(> [data-testid="player-controls"]) {
    flex: 1 1 34%;
    min-width: 208px;
  }
  [data-npb-layer] > [data-npb-secondary]:has(> [data-testid="player-controls"]) + [data-npb-secondary] {
    flex: 1 1 31%;
    min-width: 0;
  }
  [data-testid="now-playing-widget-v2"] > [data-npb-secondary] {
    margin-inline: 4px;
    gap: 4px;
  }
  [data-testid="now-playing-widget-v2"] [data-testid="cover-art-container"] {
    margin-inline-end: 2px;
  }
  [data-testid="general-controls"] { column-gap: 8px; }
  [data-testid="general-controls"] > div { gap: 4px; }
  [data-testid="general-controls"] button { min-width: 30px; min-height: 30px; }
  [data-testid="desktop-next-now-playing-bar"] [data-npb-visual-layer] > :has(> [data-npb-playback-controls]) {
    --npb-play-end-reserve: min(44cqi, 380px) !important;
  }
}

@media (max-width: 739px) {
  [data-testid="now-playing-bar"] [data-npb-layer]:has(> [data-npb-layer] > [data-npb-secondary] > [data-testid="player-controls"]) {
    height: auto;
  }
  [data-testid="now-playing-bar"] [data-npb-layer]:has(> [data-npb-secondary] > [data-testid="player-controls"]) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    height: auto;
    row-gap: 6px;
    padding-block: 7px;
  }
  [data-npb-layer] > [data-npb-secondary]:has(> [data-testid="player-controls"]) {
    grid-area: 2 / 1 / 3 / -1;
    justify-self: center;
    width: 96%;
  }
  [data-npb-layer]:has(> [data-npb-secondary] > [data-testid="player-controls"]) > :is(:first-child, [data-npb-secondary]:nth-child(3)) {
    width: 100%;
  }
}
