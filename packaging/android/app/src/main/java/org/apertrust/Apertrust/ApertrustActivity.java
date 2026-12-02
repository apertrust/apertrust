// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

package org.apertrust.Apertrust;

import com.google.androidgamesdk.GameActivity;

/**
 * The app's activity: GameActivity, which loads libapertrust.so and runs its android_main
 * (decision 122). Empty for now; it is where what native code cannot receive, a system
 * picker's result and a new intent, will be forwarded to Rust, and it holds no other logic.
 */
public class ApertrustActivity extends GameActivity {}
