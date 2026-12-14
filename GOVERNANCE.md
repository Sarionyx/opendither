# Governance

OpenDither is maintained by [@Sarionyx](https://github.com/Sarionyx), who has the final say on what
goes in and when releases happen. As the project grows, regular contributors can be invited to
become maintainers too; this file will then list them.

## How changes are decided

- **Bug fixes, docs, tests and UI polish**: open a pull request. If CI passes and the change is
  clear, it is usually merged as is.
- **New algorithms, looks, palettes or recipe keys**: these change the spec, which every engine must
  follow bit for bit. Open an issue first to agree on the idea, then a pull request that updates
  [`spec/`](spec), regenerates the vectors, and makes JavaScript, Python and Rust pass (see
  [CONTRIBUTING.md](CONTRIBUTING.md)). Help with the languages you don't know is fine: say so in the
  pull request.
- **Ports to new languages**: welcome in their own folder, once they reproduce every test vector.
- **Larger changes** (a new app, a new dependency, a change to what the apps may access): open an
  issue to discuss first. The guiding rules are in [ROADMAP.md](ROADMAP.md#principles).

## Releases

Releases follow [semantic versioning](https://semver.org/) loosely while the project is below 1.0:
the minor version (0.x) for new features, the patch (0.x.y) for fixes and small additions. A release
is a version tag, which makes CI build, test and publish every download with its checksums. Changes
are listed in [CHANGELOG.md](CHANGELOG.md).

## Conduct

Everyone follows the [code of conduct](CODE_OF_CONDUCT.md).
