# Open XML SDK validator

Checks `.pptx` packages with the Open XML SDK validator: the ECMA-376 schemas, the OPC package
rules, markup compatibility processing and the Microsoft extension schemas, at
`FileFormatVersions.Microsoft365`.

## Running

With the .NET 8 SDK installed, from this directory:

```bash
dotnet run -c Release -- <package-dir> [deck.pptx ...]
```

Without .NET, in a container:

```bash
docker run --rm -v "$PWD":/src -v <package-dir>:/decks:ro -w /src \
  mcr.microsoft.com/dotnet/sdk:8.0 dotnet run -c Release -- /decks
```

- With only a directory, every `.pptx` under it is checked.
- Decks named after the directory are checked on their own: a writer's output or a regenerated
  test deck.
- A deck listed in the directory's `invalid-packages.json` with `"checks": ["schema"]` must fail.
  A listed deck that passes is reported as a failure, so the list cannot go stale.
- The exit status is 0 only when nothing unexpected was found.
