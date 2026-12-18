#!/bin/sh
# Apertrust, a free, non-destructive, cross-platform raw photo editor
# Copyright (C) 2026  Apertrust developers
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <http://www.gnu.org/licenses/>.

# The last link of each app's command chain (decision 144; docs/packaging.md, Linux, the
# snap): the gnome extension's launcher, run before it but for the MCP server's, which
# has none, sets XDG_CONFIG_HOME to the
# per-revision $SNAP_USER_DATA, which snapd copies at every refresh. The settings, the
# recents and the cache stay in $SNAP_USER_COMMON, which it does not, as the platform's
# default folders, so the app, the CLI and the MCP server share them and the window's title
# names no folder.
# The launcher also writes the person's user-dirs.dirs (Pictures, Desktop, Downloads, with
# the real home in place of $HOME) and user-dirs.locale there, which the app finds through
# XDG_CONFIG_HOME: they are copied to the new one at each launch, so a change follows.
launcher_config="$XDG_CONFIG_HOME"
export XDG_CONFIG_HOME="$SNAP_USER_COMMON/.config"
export XDG_CACHE_HOME="$SNAP_USER_COMMON/.cache"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
for file in user-dirs.dirs user-dirs.locale; do
    if [ -f "$launcher_config/$file" ] && [ "$launcher_config" != "$XDG_CONFIG_HOME" ]; then
        cp -f "$launcher_config/$file" "$XDG_CONFIG_HOME/$file"
    fi
done
exec "$@"
