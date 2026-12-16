const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    // Path of the MetaCall shared library, it is passed by CMake (see CMakeLists.txt)
    const library = b.option([]const u8, "metacall-library", "Path of the MetaCall shared library") orelse
        @panic("Option -Dmetacall-library=<path> is required");

    const metacall = b.addModule("metacall", .{
        .root_source_file = b.path("src/root.zig"),
        .target = target,
        .optimize = optimize,
    });

    const tests = b.addTest(.{
        .root_source_file = b.path("src/tests/integrated.zig"),
        .target = target,
        .optimize = optimize,
    });

    // MetaCall logs to the standard output, which breaks the protocol of the test server, so run the tests as a plain executable
    tests.test_server_mode = false;

    tests.root_module.addImport("metacall", metacall);
    tests.linkLibC();
    tests.addObjectFile(.{ .cwd_relative = library });
    tests.addRPath(.{ .cwd_relative = std.fs.path.dirname(library).? });

    const run_tests = b.addRunArtifact(tests);

    // Always run the tests, the result depends on the loaders and scripts, which are not tracked by the cache
    run_tests.has_side_effects = true;

    const test_step = b.step("test", "Run the tests");
    test_step.dependOn(&run_tests.step);
}
