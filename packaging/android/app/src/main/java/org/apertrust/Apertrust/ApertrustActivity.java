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

import android.content.Intent;
import com.google.androidgamesdk.GameActivity;

/**
 * The app's activity: GameActivity, which loads libapertrust.so and runs its android_main
 * (decision 122). It only forwards: it starts on its own thread an intent Rust built, and
 * hands Rust what native code cannot receive, a system picker's result and a new intent.
 * It holds no other logic.
 */
public class ApertrustActivity extends GameActivity {
    /** Starts intent, which Rust built, on the activity's thread; its result comes back
     * under requestCode, or none with -1. */
    public void startForRust(Intent intent, int requestCode) {
        runOnUiThread(() -> startActivityForResult(intent, requestCode));
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        try {
            picked(requestCode, resultCode, data);
        } catch (UnsatisfiedLinkError e) {
            // A result coming before Rust has given picked its code, the process ended
            // and started again while the picker was open: nobody waits for it.
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        try {
            newIntent(intent);
        } catch (UnsatisfiedLinkError e) {
            // An intent coming before Rust has given newIntent its code, as the app
            // starts, is lost, as is one before the main window is made.
        }
    }

    /** A system picker's result, handed to Rust (apertrust-display's android.rs). */
    private native void picked(int requestCode, int resultCode, Intent data);

    /** A new intent, another app opening a file with the app as it runs, handed to Rust
     * (apertrust-display's android.rs). */
    private native void newIntent(Intent intent);
}
