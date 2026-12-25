# Contributing to MetaCall Core

MetaCall Core is systems software. Contributions should improve the project while helping everyone involved understand the problem, the implementation, and the consequences of a change.

We value respectful technical discussion, careful investigation, reproducible tests, and clear communication. A contribution is not just a patch: it is a shared engineering process.

## Respect people and their time

Talk to contributors and maintainers as people.

- Explain your reasoning in your own words. Do not treat a person as an interface for prompts or automated output.
- Be considerate of other people's time and attention. Keep discussions focused, provide the relevant context, and avoid making others reverse-engineer what you meant.
- Do not send large, unexplained blocks of generated code or generated text and expect someone else to understand or review them.
- If you use an AI tool, you are still responsible for every line, claim, test, and design decision you submit. Be able to explain and debug the result without relying on the tool.
- Prefer a small, reproducible technical demonstration over a long explanation that cannot be verified.

There is no expectation that contributors use AI tools. Understanding the system, learning from the code, and communicating directly with other developers are valuable parts of contributing.

## Start with an issue

**Open an issue before starting a pull request.**

The issue is where the problem is described and discussed before implementation begins. It helps establish whether the behavior is a bug, what the expected behavior should be, and whether a proposed approach fits the project.

A useful issue should include:

- A concise description of the problem.
- The expected behavior and the actual behavior.
- The environment and relevant versions or configuration.
- Exact terminal commands needed to reproduce the problem.
- The complete, relevant error output or logs.
- A minimal example or test case when possible.
- What you have already investigated.

For a bug, focus on observable behavior. Avoid guessing at the cause until there is evidence.

Wait for the issue to be acknowledged and for the scope of the work to be clear before investing time in a patch. If the issue already exists, add useful information to that discussion instead of opening a duplicate.

Issues: <https://github.com/metacall/core/issues>

## Pull request admission

Pull requests from contributors without write access are checked automatically when they are opened or reopened. A pull request stays open only if its description links an issue in this repository (for example `Fixes #123`) that is:

1. open,
2. labeled `ready` by a maintainer, and
3. assigned to the author of the pull request.

Otherwise it is closed with a comment that says which check failed. Draft pull requests are checked too.

To get an issue ready, comment on it and ask to work on it. A maintainer labels it `ready` once the scope is agreed and assigns it to you. Then open the pull request with `Fixes #<issue number>` in its description.

A pull request closed this way cannot be reopened by its author, and editing its description does not run the check again. Once the issue is ready and assigned to you, open a new pull request from the same branch.

Maintainers and bots are not checked. The check is done by [metacall/contributing-action](https://github.com/metacall/contributing-action).

## Reproduce the problem with a test

A bug fix must include a regression test that demonstrates the reported failure.

The test should:

1. Exercise the behavior that is broken.
2. Fail against the current, unfixed code for the reason described in the issue.
3. Pass after the fix is applied.
4. Be focused and deterministic, avoiding unrelated dependencies where possible.

The failing test is important evidence. It shows that the issue is reproducible and that the test actually detects the defect. A test that passes before the fix does not establish that the bug has been captured.

For changes that are not bug fixes, add or update tests that verify the intended behavior. Explain why a test cannot reasonably be added if the change genuinely cannot be tested automatically.

## The pull request and CI process

Follow this sequence for bug fixes:

1. **Create and discuss the issue.** Agree on the problem and its scope before opening a PR.
2. **Prepare a regression test.** Implement the test on your own branch and verify that it fails against the unfixed code.
3. **Open a pull request containing the test.** The PR should make the failure reproducible. Do not include the fix yet.
4. **Run CI on your fork if possible.** The preferred approach is to push the test-only change to the `develop` branch of your fork, run the applicable CI workflows there, and share the direct CI run URL in the PR or issue. This lets the failure be validated without using CI resources on the main repository.
5. **Wait for validation.** The maintainers will review the reproduction and confirm that the test fails for the expected reason. If you cannot run CI on your fork, explain why and coordinate with the maintainers; they can run the relevant checks.
6. **Push the fix as a new commit.** Once the failing test has been validated, add the fix without removing or weakening the regression test.
7. **Run CI again.** Run the same relevant checks on your fork and share the new CI run URL. The test must now pass, and the rest of the applicable checks must remain successful.
8. **Request final review.** Maintainers review the implementation and verification results. The change is merged after it has been approved and the required checks pass.

In short: first demonstrate the failure, then fix it, then demonstrate that the failure is gone.

Do not mark a test as failing merely because the build is broken for an unrelated reason. Include enough logs and context to show what happened. If the test fails for a different reason, investigate and correct the reproduction before asking for validation.

### Why run CI on your fork?

Running CI on your fork is preferred because it keeps exploratory and test-only runs off the main repository's CI resources. It also gives reviewers a direct, reproducible run to inspect.

When sharing a run, include the full URL to the CI run, not just a statement that CI passed or failed. Identify which commit was tested and whether it contains only the regression test or also the fix.

The `develop` branch mentioned here is the branch to use on your fork for this validation workflow. Make sure your pull request targets the repository branch requested by the maintainers; do not assume that the target branch is the same as your fork's CI branch.

## Build and test

MetaCall Core uses CMake and CTest. The project documentation describes helper scripts for preparing the environment, configuring the build, and compiling the project. These scripts are generally the most consistent way to prepare a development environment.

From the repository root, the documented workflow is:

```sh
./tools/metacall-environment.sh
./tools/metacall-configure.sh
./tools/metacall-build.sh
```

The scripts accept options for build type, language components, tests, and diagnostics. Consult their help or the project documentation when you need a specific configuration.

If you already have a configured build directory, you can build and run tests with CMake and CTest. For example:

```sh
cmake --build build
ctest --test-dir build --output-on-failure
```

To run one test by name:

```sh
ctest --test-dir build -R '<test-name>' --output-on-failure
```

For verbose output:

```sh
ctest --test-dir build -VV -R '<test-name>'
```

Use the actual test name and build configuration relevant to the issue. Include the exact command and useful output when reporting a result.

Some changes may require a particular loader, runtime, platform, compiler, or CMake option. State those requirements clearly. Do not claim that the full test suite passed if you only ran one targeted test.

For formatting and line-ending checks, the project documents these commands:

```sh
cmake -DMODE=check -P cmake/Format.cmake
cmake -DMODE=eol -P cmake/Format.cmake
```

The configured build may also provide the `clang-format-check` and `eol-check` targets. Follow the repository's current CI configuration and the maintainers' instructions for the checks required by your change.

See the project build documentation for additional options, sanitizers, coverage, and platform-specific instructions:

<https://github.com/metacall/core/blob/develop/docs/README.md>

## Writing a good pull request

A pull request should make review straightforward. Include:

- A link to the issue it addresses.
- A short explanation of the root cause, supported by evidence.
- The design or implementation decision and why it is appropriate.
- The regression test and what it verifies.
- The exact commands used to build and test.
- Links to the CI runs on your fork, including the failing test-only run and the passing run after the fix.
- Any limitations, platform differences, or follow-up work.

Keep changes focused. Avoid unrelated refactoring, formatting changes, or generated files that make the actual change harder to review.

Do not remove a failing regression test, weaken its assertions, or change its expected result simply to make CI green. If the test needs to change, explain why and discuss it in the issue or PR.

## Technical discussion and review

Review is a collaborative engineering activity. Be open to questions and explain the reasoning behind your decisions. Reviewers should be specific and constructive; contributors should respond to technical concerns with evidence, experiments, or code changes.

When something is unclear, ask. When you disagree, explain the technical trade-offs respectfully. The goal is to understand and improve the software, not to win an argument.

A useful review discussion should help the next person understand why the code works and what assumptions it depends on.

## Before requesting a merge

Check that:

- [ ] An issue exists, is labeled `ready` and assigned to you, and the PR refers to it.
- [ ] The change is limited to the agreed scope.
- [ ] A regression test reproduces the original problem.
- [ ] The test was observed failing against the unfixed code.
- [ ] The fix is a separate commit after the failure was validated.
- [ ] The regression test passes with the fix.
- [ ] Relevant build, test, formatting, and line-ending checks have been run.
- [ ] CI run URLs and tested commit references are included.
- [ ] The PR description explains the behavior and implementation clearly.
- [ ] You understand and can explain the submitted code.

Thank you for taking the time to understand MetaCall and improve it with the community.
