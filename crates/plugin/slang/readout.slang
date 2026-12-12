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

// The places a readout of places measures at (decision 139; docs/engine.md, Readouts at
// places), the Slang twin of apertrust-plugin's ReadoutPlace: a uniform block the engine
// writes, ReadoutPlace::block, which the readout's pass binds as ReadoutPlaces, N places
// for a readout whose manifest declares N.
module readout;

// A place's kind, ReadoutPlace::MISSED, POINT and AREA.
public static const uint PLACE_MISSED = 0;
public static const uint PLACE_POINT = 1;
public static const uint PLACE_AREA = 2;

// One place, ReadoutPlace::words: a box in the operation's input pixels at the pipe's
// scale, as the input buffer holds them.
public struct ReadoutPlace
{
    // Left, top, right and bottom, right and bottom exclusive: a point's one pixel, a
    // missed place's zeros.
    public uint4 bounds;
    // Its kind in x, PLACE_* above; the rest zeros.
    public uint4 kind;
};

// The block of N places, in the order the readout was asked at, those not asked missed.
public struct ReadoutPlaces<let N : int>
{
    public ReadoutPlace places[N];
};
