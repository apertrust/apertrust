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

// The viewport pipe's downscale (decision 12): a box filter from the source image down
// to the output's size, each output pixel the mean of the source pixels whose right and
// bottom edges fall inside it: output pixel o covers source pixels o × source / output
// up to, not including, (o + 1) × source / output, in integers, so the planner knows
// each footprint exactly. The output is never larger than the source, which the setup
// checks, so every footprint has a pixel. A tile of the viewport (decision 14) writes
// the output pixels the header's size covers from its origin, reading a part of the
// source, its demosaic tile, that holds their footprints: the same sums in the same
// order as the whole image's. `main_region` writes into a buffer that holds one region
// of the output alone, at the output origin and with the rows its uniforms give: the
// zoomed view's detail between Fit and 100% (decision 99), and with geometry the region
// the first operation after the raw stage reads (decision 16). The engine's own pass, after demosaic; not a darktable port: no golden case and
// no derivatives. Its footprints are box_downscale.slang's `footprint_start`, and its
// sums `footprint_mean`'s, added in the same order, which an operation that downscales
// what it computes at full resolution takes (decision 15).

import pass;
import box_downscale;

struct DownscaleParams
{
    // The whole source, the developed image at full resolution, and the whole output.
    uint source_width;
    uint source_height;
    uint output_width;
    uint output_height;
    // Where the input's first pixel lies in the source, and its rows' length.
    uint input_x;
    uint input_y;
    uint input_width;
    uint _pad;
};

struct Params
{
    PassHeader pass;
    DownscaleParams downscale;
};

// `main_region`'s: the whole output's footprints, as `main`'s, and the region of it the
// output buffer holds, so its pixel o lies at o less the region's corner in it.
struct DownscaleRegionParams
{
    DownscaleParams downscale;
    // The region's corner in the whole output, and the output buffer's rows' length.
    uint output_x;
    uint output_y;
    uint output_row;
    uint _pad;
};

struct RegionParams
{
    PassHeader pass;
    DownscaleRegionParams downscale;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;
// `main_region`'s uniform block, at a binding of its own, so `main` binds only its own and
// its plans keep their bytes.
[[vk::binding(3, 0)]] ConstantBuffer<RegionParams> region_params;

// The input, a part of the source whose first pixel lies at (x, y) of it.
struct Source : IDownscaleSource<float4>
{
    uint x;
    uint y;
    uint width;

    float4 read(uint sx, uint sy)
    {
        return input[(sy - y) * width + sx - x];
    }
};

// A workgroup's 16 × 16 output pixels read their footprints together, a row of each
// footprint at a time, in chunks of `CHUNK` source pixels that its invocations load side
// by side into workgroup memory, so neighbouring invocations read neighbouring pixels
// whatever the footprint's size. Each reading its own footprint, as `footprint_mean`
// does, neighbours read a footprint apart, a cache line or more from half the fitted
// scale down, which took the Radeon 780M about six times as long as at the fitted scale
// on a 61 MP raw (#1822). Each output pixel still adds its footprint's pixels row by row
// in `footprint_mean`'s order, from 0, so the sums are its own bit for bit.
static const uint GROUP = 16;
static const uint CHUNK = 32;

// One row of each footprint of the workgroup's rows of output pixels: row j of it holds
// a chunk of the source row its j-th row of output pixels reads.
groupshared float4 chunk[GROUP][CHUNK];

// The mean of the footprint of output pixel `first` + `local`, in the workgroup whose
// first output pixel is `first`, `count` of them across and down inside the pass, as
// `footprint_mean` gives it. Every invocation of the workgroup calls it, those past
// `count` too, so each reaches every barrier; what they return is never written.
float4 workgroup_mean(Source part, uint2 first, uint2 count, uint2 local, uint2 source,
                      uint2 size)
{
    uint2 o = first + local;
    bool inside = all(local < count);
    uint2 start = footprint_start(o, source, size);
    uint2 end = footprint_start(o + 1, source, size);
    // The source columns the workgroup's footprints cover, and the most rows a footprint
    // has, from the uniforms and the workgroup alone, so every invocation reaches each
    // barrier.
    uint left = footprint_start(first, source, size).x;
    uint right = footprint_start(first + count, source, size).x;
    uint rows = (source.y + size.y - 1) / size.y;
    float4 sum = float4(0);
    for (uint k = 0; k < rows; k++)
    {
        // Row k of each footprint of the workgroup's rows, if it has one.
        bool row = local.y < count.y && start.y + k < end.y;
        for (uint from = left; from < right; from += CHUNK)
        {
            if (row)
            {
                for (uint i = local.x; i < CHUNK && from + i < right; i += GROUP)
                    chunk[local.y][i] = part.read(from + i, start.y + k);
            }
            GroupMemoryBarrierWithGroupSync();
            if (inside && row)
            {
                for (uint x = max(start.x, from); x < min(end.x, from + CHUNK); x++)
                    sum = sum + chunk[local.y][x - from];
            }
            GroupMemoryBarrierWithGroupSync();
        }
    }
    return sum / float4(int((end.x - start.x) * (end.y - start.y)));
}

// The workgroup's first output pixel in the whole output and how many of its pixels
// across and down lie inside the pass, from the pass header's origin and size.
void workgroup(PassHeader pass, uint2 group, out uint2 first, out uint2 count)
{
    uint2 from = group * GROUP;
    first = uint2(pass.origin_x, pass.origin_y) + from;
    count = min(uint2(GROUP), uint2(pass.width, pass.height) - from);
}

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    DownscaleParams p = params.downscale;
    uint2 first, count;
    workgroup(params.pass, group.xy, first, count);
    uint2 source = uint2(p.source_width, p.source_height);
    uint2 size = uint2(p.output_width, p.output_height);
    Source part = { p.input_x, p.input_y, p.input_width };
    float4 mean = workgroup_mean(part, first, count, local.xy, source, size);
    uint2 o = first + local.xy;
    if (all(local.xy < count))
        output[o.y * p.output_width + o.x] = mean;
}

// `main`, writing into a buffer that holds the region of the output from
// (output_x, output_y), output_row pixels a row: the pass header's origin and size are in
// the whole output, and lie inside that region.
[shader("compute")]
[numthreads(16, 16, 1)]
void main_region(uint3 group: SV_GroupID, uint3 local: SV_GroupThreadID)
{
    DownscaleRegionParams r = region_params.downscale;
    DownscaleParams p = r.downscale;
    uint2 first, count;
    workgroup(region_params.pass, group.xy, first, count);
    uint2 source = uint2(p.source_width, p.source_height);
    uint2 size = uint2(p.output_width, p.output_height);
    Source part = { p.input_x, p.input_y, p.input_width };
    float4 mean = workgroup_mean(part, first, count, local.xy, source, size);
    uint2 o = first + local.xy;
    if (all(local.xy < count))
        output[(o.y - r.output_y) * r.output_row + o.x - r.output_x] = mean;
}
