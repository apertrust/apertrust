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

// An exact selection on the GPU: the value of rank `rank` among a whole image's values in
// ascending order, found as a radix select on the values' bits, from the top, in three
// digits of 11, 11 and 10 bits, with no readback. A pass calling select_start, one
// workgroup, clears the bins and starts a selection; then each digit takes two
// whole-image passes (decision 15), one calling count_digit, which counts the values whose
// higher digits match the prefix found so far into bins, with integer atomics (decision
// 19), and one calling scan_digit, one workgroup, which finds the bin the rank falls in
// and extends the prefix with it.
//
// Haze removal's two quantiles, darktable's _quick_select() exactly, and Tones' anchors
// among its guide's cells (decision 131) take it, the helper two operations share
// (decision 65). The kernel says where the bins and the selection's state live
// (ISelectState) and which values it selects among (ISelectValues).
module select;

// The bins of the widest digit, 11 bits.
public static const uint SELECT_BINS = 2048;
// Values a side each invocation of count_digit adds up, so fewer, larger workgroups each
// clear and add up their 8 KB of bins once: its pass dispatches the values' size divided
// by it, rounded up.
public static const uint SELECT_BLOCK = 4;

// Every pass is a workgroup of 16 × 16.
static const uint WORKGROUP = 256;

// The value's bits in an order the unsigned integers keep: negative values' bits
// flipped, positive values' sign bit set, -0 taken as +0 as a comparison of floats
// takes it.
public uint order_key(float value)
{
    uint bits = asuint(value);
    if (bits == 0x80000000u)
        bits = 0u;
    return (bits & 0x80000000u) != 0u ? ~bits : bits | 0x80000000u;
}

public float from_order_key(uint key)
{
    return asfloat((key & 0x80000000u) != 0u ? key & 0x7fffffffu : ~key);
}

// The bits below this digit, and the digit's own.
uint digit_shift(uint digit)
{
    return digit == 0u ? 21u : (digit == 1u ? 10u : 0u);
}

uint digit_bits(uint digit)
{
    return digit == 2u ? 10u : 11u;
}

// Where a selection keeps its bins, SELECT_BINS words of integer atomics, and its state:
// the prefix found so far and the rank left within it.
public interface ISelectState
{
    public uint bin(uint k);
    public void add_to_bin(uint k, uint count);
    public void clear_bin(uint k);
    public uint prefix();
    public uint rank();
    public void set(uint prefix, uint rank);
}

// The values a selection selects among, `size` of them across and down: the value at
// `at`, and whether the selection counts it.
public interface ISelectValues
{
    public bool value(uint2 at, out float value);
}

// Clears the bins and starts a selection of rank `rank`: invocation `t` of one
// workgroup.
public void select_start<S : ISelectState>(S state, uint rank, uint t)
{
    for (uint bin = t; bin < SELECT_BINS; bin += WORKGROUP)
        state.clear_bin(bin);
    if (t == 0u)
        state.set(0u, rank);
}

groupshared Atomic<uint> shared_bins[SELECT_BINS];

// Counts this digit of the values whose higher digits match the prefix, over a block of
// SELECT_BLOCK × SELECT_BLOCK values per invocation: `id` the invocation, `t` its index
// in the workgroup, `size` the values across and down.
public void count_digit<S : ISelectState, V : ISelectValues>(S state, V values, uint digit, uint2 id,
                                                             uint2 size, uint t)
{
    for (uint bin = t; bin < SELECT_BINS; bin += WORKGROUP)
        shared_bins[bin].store(0u);
    GroupMemoryBarrierWithGroupSync();
    uint mask = (1u << digit_bits(digit)) - 1u;
    uint prefix = state.prefix();
    for (uint by = 0u; by < SELECT_BLOCK; by++)
    {
        for (uint bx = 0u; bx < SELECT_BLOCK; bx++)
        {
            uint2 at = uint2(SELECT_BLOCK * id.x + bx, SELECT_BLOCK * id.y + by);
            if (at.x >= size.x || at.y >= size.y)
                continue;
            float value;
            bool counted = values.value(at, value);
            uint key = order_key(value);
            if (counted && (digit == 0u || (key >> digit_shift(digit - 1u)) == prefix))
                shared_bins[(key >> digit_shift(digit)) & mask].add(1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    for (uint bin = t; bin < SELECT_BINS; bin += WORKGROUP)
    {
        uint count = shared_bins[bin].load();
        if (count != 0u)
            state.add_to_bin(bin, count);
    }
}

groupshared uint shared_sums[WORKGROUP];

// One workgroup: the bin the rank falls in, which extends the prefix; the bins cleared
// for the next digit. The invocation that finds it writes the state and returns true,
// with the prefix and the rank left; after the last digit, digit 2, the prefix is the
// selection's value's order key (from_order_key) and the rank its rank among the values
// equal to it.
public bool scan_digit<S : ISelectState>(S state, uint digit, uint t, out uint prefix, out uint rank)
{
    uint per = (1u << digit_bits(digit)) / WORKGROUP;
    uint first = t * per;
    // Read before the barriers, so the invocation that finds the bin cannot change them
    // under another. The first barrier is a device memory one as well: WGSL's workgroup
    // barrier orders workgroup memory alone, so without it a compiler or driver could move
    // these loads of storage past the finder's store of the state below.
    rank = state.rank();
    prefix = state.prefix();
    uint sum = 0u;
    for (uint k = 0u; k < per; k++)
        sum += state.bin(first + k);
    shared_sums[t] = sum;
    DeviceMemoryBarrierWithGroupSync();
    for (uint offset = 1u; offset < WORKGROUP; offset *= 2u)
    {
        uint add = t >= offset ? shared_sums[t - offset] : 0u;
        GroupMemoryBarrierWithGroupSync();
        shared_sums[t] += add;
        GroupMemoryBarrierWithGroupSync();
    }
    uint inclusive = shared_sums[t];
    uint below = inclusive - sum;
    bool found = rank >= below && rank < inclusive;
    if (found)
    {
        uint bin = first;
        for (uint k = 0u; k < per; k++)
        {
            uint count = state.bin(first + k);
            if (rank < below + count)
            {
                bin = first + k;
                break;
            }
            below += count;
        }
        rank -= below;
        prefix = (prefix << digit_bits(digit)) | bin;
        state.set(prefix, rank);
    }
    for (uint k = 0u; k < per; k++)
        state.clear_bin(first + k);
    return found;
}
