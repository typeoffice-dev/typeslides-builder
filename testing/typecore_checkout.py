"""Where the TypeCORE checkout this workspace builds with stands, for the scripts that read its
files (the model generator, the schemas, the shared fixtures and readings, the shared crates'
sources). Run as a script, it prints the checkout's path."""
import json
import os
import subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def root(repo=ROOT):
    """`$TYPECORE_DIR`, else the checkout `cargo metadata` resolves for the workspace at `repo`
    (the pinned commit's checkout, or the checkout a local patch names)."""
    if os.environ.get("TYPECORE_DIR"):
        return os.path.abspath(os.environ["TYPECORE_DIR"])
    out = subprocess.run(["cargo", "metadata", "--format-version", "1", "--offline",
                          "--manifest-path", os.path.join(repo, "Cargo.toml")],
                         check=True, capture_output=True, text=True).stdout
    for package in json.loads(out)["packages"]:
        if package["name"] == "typecore-model":
            # <root>/crates/typecore-model/Cargo.toml
            return os.path.dirname(os.path.dirname(os.path.dirname(package["manifest_path"])))
    raise RuntimeError(f"the workspace at {repo} resolves no typecore-model")


def model_gen():
    """TypeCORE's model generator folder, for `sys.path`."""
    return os.path.join(root(), "tools", "model-gen")


def path(*parts):
    """A file or folder of the checkout."""
    return os.path.join(root(), *parts)


def schemas(*parts):
    """TypeCORE's `testing/schemas`, or a file under it; the folder is also where `verify` is
    imported from."""
    return path("testing", "schemas", *parts)


def xsd_scope():
    """The ECMA-376 schema files the presentation's types come from, as its configuration of
    TypeCORE's generator (`scripts/model-gen.json`) names them."""
    with open(os.path.join(ROOT, "scripts", "model-gen.json"), encoding="utf-8") as f:
        return set(json.load(f)["xsd"])


if __name__ == "__main__":
    print(root())
