// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2021-2026  darktable developers (ported from src/iop/crop.c)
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

// Crop, ported from darktable src/iop/crop.c, process(), which copies its input region,
// the window, with dt_iop_copy_image_roi (src/common/imagebuf.c): each output pixel the
// input pixel its backward map names, its place in the output stage plus the window's
// corner, less the input region's own corner, all four channels, with no interpolation.
// Every window is a translation, so the operation's prepare returns no pass and the
// planner hands the input's buffer on: this kernel runs in its own test, and later as a
// mask's warp (darktable's distort_mask). It has no continuous parameter, so it exports
// no derivatives.

import pass;

struct CropParams
{
    // The window's corner in the input stage at the pipe's scale, less the output
    // region's corner: where the output stage's origin lies in the input stage.
    uint corner_x;
    uint corner_y;
    // The input region's corner in its stage, and its width.
    uint input_x;
    uint input_y;
    uint input_width;
    uint reserved0;
    uint reserved1;
    uint reserved2;
};

struct Params
{
    PassHeader pass;
    CropParams crop;
};

[[vk::binding(0, 0)]] StructuredBuffer<float4> input;
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> output;
[[vk::binding(2, 0)]] ConstantBuffer<Params> params;

[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 id: SV_DispatchThreadID)
{
    if (id.x >= params.pass.width || id.y >= params.pass.height)
        return;
    CropParams p = params.crop;
    uint x = params.pass.origin_x + id.x + p.corner_x - p.input_x;
    uint y = params.pass.origin_y + id.y + p.corner_y - p.input_y;
    output[id.y * params.pass.width + id.x] = input[y * p.input_width + x];
}
