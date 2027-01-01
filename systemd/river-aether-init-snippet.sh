#!/bin/sh

AETHER_STATE_HOME="${XDG_STATE_HOME:-$HOME/.local/state}"
AETHER_RIVER_THEME="$AETHER_STATE_HOME/aether/generated/river/aether-theme.sh"

if [ -f "$AETHER_RIVER_THEME" ]; then
    . "$AETHER_RIVER_THEME"
fi

riverctl map normal Super Space spawn "aetherctl launcher toggle"
riverctl map normal Super Return spawn "aetherctl hub toggle"
riverctl map normal Super V spawn "aetherctl clipboard toggle"
riverctl map normal Super+Shift W spawn "aetherctl picker toggle"
riverctl map normal Super W spawn "aetherctl wallpaper next"
riverctl map normal Super S spawn "aetherctl session toggle"
