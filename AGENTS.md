# Working on Apsis

Use one owner and one isolated branch or worktree per Linear assignment. Read the linked roadmap, relevant ADRs and dependency commits. Coordinate changes to shared manifests and interfaces with the integrator. Get repository owner review for toolchain and dependency changes. Record each proposed dependency's purpose, exact resolution in Cargo.lock and license. Use `clap` for Rust command-line argument parsing, including internal subcommands.

Squash and merge GitHub pull requests.

Run the README checks before handoff. Record exact commands, environment, and results in the work log. Record skipped hardware checks and the missing prerequisite. Review error paths, bounds, resource cleanup, compatibility and each unsafe invariant. Lab access requires authorization. Provisioning and physical-host changes require separate explicit authorization.

## Example assignment

**APS-5 / GEN-01.** Deliver a clean-checkout build with core and probe crates. Read the Genesis roadmap and architecture ADR. Own workspace manifests, the pinned toolchain and the two crate directories. Prerequisites are empty. Run format, lint, tests and build on Linux. Device access is optional for this ticket. Keep KVM ioctls, guest execution and host changes outside the assignment.

## Example handoff

List the branch and commit, changed files, toolchain and dependency choices, command results, and outstanding hardware work. Link the work log and the review. The integrator checks the acceptance criteria before closing the Linear issue.
