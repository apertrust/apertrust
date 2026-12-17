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

// The count behind a tone mapper's input histogram (decision 19; docs/engine.md,
// Readouts), which AgX's input_histogram and Sigmoid's sigmoid_input_histogram share:
// what the curve reads of each pixel of the input, on the axis of the tool's strip from 0
// at its left to 1 at its right, counted into HISTOGRAM_BINS bins, three counts a pixel,
// so the ends hold what lies beyond them. The operation gives the read (IHistogramRead)
// and its entry point, which calls count_input_histogram; the engine dispatches it in the
// viewport alone, after main, and clears the counts first. Counts are integers, so atomics
// add them: first in workgroup memory, then each workgroup's non-zero bins into the
// counts buffer. Each invocation counts COUNT_BLOCK x COUNT_BLOCK pixels, COUNT_STEP
// apart, so a workgroup counts 64 x 64; the pass header's size is the invocations. Its
// 256 bins are one an invocation of the workgroup, which clears and adds its own.
module input_histogram;

public static const uint HISTOGRAM_BINS = 256;
static const uint COUNT_BLOCK = 4;
static const uint COUNT_STEP = 16;

[[vk::binding(10, 0)]] RWStructuredBuffer<Atomic<uint>> counts;

groupshared Atomic<uint> shared_counts[HISTOGRAM_BINS];

// What the curve reads of a pixel, the operation's own.
public interface IHistogramRead
{
    // The three values the curve reads of the input's pixel i, each on the strip's axis,
    // 0 at its left and 1 at its right.
    float3 encoded(uint i);
};

// The bin of an encoded value, from 0 to 1: limited as a float before it is converted,
// since a float beyond a uint's range converts differently on different GPUs, and as an
// integer after, since a NaN converts to whatever the GPU chooses.
uint histogram_bin(float encoded)
{
    float at = encoded * float(HISTOGRAM_BINS);
    return min(uint(clamp(at, 0.0, float(HISTOGRAM_BINS - 1))), HISTOGRAM_BINS - 1);
}

// The count, from a [numthreads(16, 16, 1)] entry point's group, local and index ids,
// over an input of size pixels. Call it from the entry point's uniform control flow: it
// holds the workgroup's barriers.
public void count_input_histogram<R : IHistogramRead>(R read, uint2 size, uint3 group, uint3 local, uint index)
{
    shared_counts[index].store(0);
    GroupMemoryBarrierWithGroupSync();
    uint2 first = group.xy * (COUNT_BLOCK * COUNT_STEP) + local.xy;
    for (uint by = 0; by < COUNT_BLOCK; by++)
    {
        for (uint bx = 0; bx < COUNT_BLOCK; bx++)
        {
            uint2 at = first + uint2(bx, by) * COUNT_STEP;
            if (at.x < size.x && at.y < size.y)
            {
                float3 encoded = read.encoded(at.y * size.x + at.x);
                shared_counts[histogram_bin(encoded.x)].add(1);
                shared_counts[histogram_bin(encoded.y)].add(1);
                shared_counts[histogram_bin(encoded.z)].add(1);
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    uint count = shared_counts[index].load();
    if (count != 0)
        counts[index].add(count);
}
