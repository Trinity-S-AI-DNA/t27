const std = @import("std");
const mem = std.mem;

const THEME_LIGHT = 0;
const THEME_DARK = 1;

// Import generated modules
const sb = @import("gen/t27f/vf_storybook.zig");
const ui_kit = @import("gen/t27f/ui_kit.zig");
const vf_theme = @import("gen/t27f/vf_theme.zig");
const vf_render = @import("gen/t27f/vf_render.zig");
const vf_pixel = @import("gen/t27f/vf_pixel.zig");

// ============================================================================
// PPM Writer (simple, no external dependencies)
// ============================================================================

fn write_ppm_file(allocator: mem.Allocator, io: std.Io, output_path: []const u8, width: u32, height: u32, rgb_buffer: []const u8) !void {
    // Open file using Zig 0.16 std.Io.Dir API
    const cwd = std.Io.Dir.cwd();
    const file = try cwd.createFile(io, output_path, .{});
    defer file.close(io);
    
    var ppm_buf = try Buffer.init(allocator, ppm_size_estimate(width, height));
    defer ppm_buf.deinit(allocator);

    // Write PPM header
    try ppm_buf.write("P6\n");
    try ppm_buf.write_fmt("{} {}\n", .{ width, height });
    try ppm_buf.write("255\n");
    
    // Write RGB data
    try ppm_buf.write(rgb_buffer);
    
    // Write to file
    try file.writeStreamingAll(io, ppm_buf.data[0..ppm_buf.len]);
}

fn ppm_size_estimate(width: u32, height: u32) usize {
    const header_size = 20; // "P6\nW H\n255\n" with some margin
    const pixel_data = width * height * 3;
    return header_size + pixel_data;
}

const Buffer = struct {
    data: []u8,
    len: usize,

    fn init(allocator: mem.Allocator, capacity: usize) !Buffer {
        const data = try allocator.alloc(u8, capacity);
        return .{ .data = data, .len = 0 };
    }

    fn write(self: *Buffer, data: []const u8) !void {
        if (self.len + data.len > self.data.len) {
            return error.BufferFull;
        }
        std.mem.copyForwards(u8, self.data[self.len..], data);
        self.len += data.len;
    }

    fn write_fmt(self: *Buffer, comptime fmt: []const u8, args: anytype) !void {
        const written = std.fmt.bufPrint(self.data[self.len..], fmt, args) catch return error.BufferFull;
        self.len += written.len;
    }

    fn deinit(self: *Buffer, allocator: mem.Allocator) void {
        allocator.free(self.data);
    }
};

// ============================================================================
// Rendering Logic
// ============================================================================

fn render_story(allocator: mem.Allocator, io: std.Io, story_idx: u32, theme: u8, width: u32, output_dir: []const u8) !void {
    // Get the graph for this story
    const graph = sb.sb_graph(story_idx);
    
    // Copy vf_storybook.VfGraph to vf_render.VfGraph (identical layout)
    const render_graph: vf_render.VfGraph = .{
        .contract_version = graph.contract_version,
        .theme = theme,
        .viewport_w = width,
        .viewport_h = graph.viewport_h,
        .node_count = graph.node_count,
        .kind = graph.kind,
        .parent = graph.parent,
        .props = graph.props,
        .text = graph.text,
        .label = graph.label,
        .label_ref = graph.label_ref,
        .variant = graph.variant,
        .state = graph.state,
        .test_id = graph.test_id,
        .display = graph.display,
        .direction = graph.direction,
        .direction_md = graph.direction_md,
        .columns = graph.columns,
        .gap = graph.gap,
        .padding = graph.padding,
        .margin = graph.margin,
        .@"align" = graph.@"align",
        .justify = graph.justify,
        .grow = graph.grow,
        .shrink = graph.shrink,
        .basis = graph.basis,
        .min_w = graph.min_w,
        .max_w = graph.max_w,
        .min_h = graph.min_h,
        .max_h = graph.max_h,
    };
    
    // Generate layout
    const layout = vf_render.vf_layout(render_graph);
    
    // Allocate RGB buffer
    const pixel_count = width * layout.h[0];
    const rgb_buffer_size = pixel_count * 3;
    const rgb_buffer = try allocator.alloc(u8, rgb_buffer_size);
    defer allocator.free(rgb_buffer);
    
    // Clear buffer
    @memset(rgb_buffer, 0);
    
    // Render
    const result = vf_render.vf_render_rgb(render_graph, layout, rgb_buffer, width, layout.h[0]);
    if (result != 0) {
        std.log.err("Render failed with code {d}", .{ result });
        return error.RenderFailed;
    }
    
    // Get story ID
    const story_id = sb.sb_id(story_idx);
    
    // Prepare output path
    const theme_name = if (theme == THEME_LIGHT) "th_paper" else "th_t27";
    const output_path = try std.fmt.allocPrint(allocator, "{s}/{s}/{d}/{s}.ppm", .{
        output_dir, theme_name, width, story_id,
    });
    defer allocator.free(output_path);
    
    // Create directory if needed
    const dir_path = output_path[0..mem.lastIndexOf(u8, output_path, "/").?];
    try std.Io.Dir.createDirPath(std.Io.Dir.cwd(), io, dir_path);
    
    // Write PPM file
    try write_ppm_file(allocator, io, output_path, width, layout.h[0], rgb_buffer);
    
    std.log.info("Rendered: {s}", .{output_path});
}

// ============================================================================
// Main
// ============================================================================

pub fn main() !void {
    const allocator = std.heap.page_allocator;
    
    // Initialize Threaded Io
    var threaded_io = std.Io.Threaded.init(allocator, .{});
    defer threaded_io.deinit();
    const io = threaded_io.io();
    
    // Create output directory
    const output_dir = "output/t27f_ui_kit_renders";
    try std.Io.Dir.createDirPath(std.Io.Dir.cwd(), io, output_dir);
    
    // Render all stories (32 stories × 2 themes × 3 widths)
    const widths = [_]u32{ 375, 768, 1280 };
    
    for (0..sb.sb_count()) |story_idx| {
        for ([_]u8{ THEME_LIGHT, THEME_DARK }) |theme| {
            for (widths) |width| {
                std.log.info("Rendering story {d}: {s} @ {d}px (theme={d})", .{
                    story_idx, sb.sb_id(@intCast(story_idx)), width, theme,
                });
                
                render_story(allocator, io, @intCast(story_idx), theme, width, output_dir) catch |err| {
                    std.log.err("Failed to render story {d}: {}", .{ story_idx, err });
                    continue;
                };
            }
        }
    }
    
    std.log.info("Rendering complete!", .{});
}