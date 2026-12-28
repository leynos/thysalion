"""Check the published scene examples and the marker contract."""

import fnmatch
import json

import pytest

from scripts.guide_examples import GUIDE, commands, examples


@pytest.mark.parametrize("damage", ["unmarked", "missing", "duplicate", "unterminated"])
def test_invalid_fence(damage: str) -> None:
    """Reject ambiguous markers even if the remaining document is valid."""
    marker = "<!-- tested-example: sample -->"
    valid = f"{marker}\n```sh\nmake demo\n```"
    assert examples(valid) == {"sample": "make demo"}, "valid marker rejected"
    broken = {
        "unmarked": valid.removeprefix(marker),
        "missing": valid.replace("sample", ""),
        "duplicate": f"{valid}\n{valid}",
        "unterminated": valid.removesuffix("```"),
    }
    with pytest.raises(ValueError):
        examples(broken[damage])


def test_scene_tools_agree() -> None:
    """The validator, editor and publisher must target the same scene version."""
    guide = examples(GUIDE.read_text(encoding="utf-8"))
    write, check = commands("scene-schema-publisher")
    assert write[-4] == "--write" and check[-4] == "--check", "publisher mode mismatch"
    assert write[-3:] == check[-3:], "publisher versions differ"
    directory, flag, version = write[-3:]
    assert flag == "--expect-version", "version flag missing"
    schema = f"{directory}/scene-document-{version}.schema.json"
    (validator,) = commands("scene-schema-validation")
    assert validator[:-1] == [
        "uvx",
        "--from",
        "check-jsonschema==0.38.0",
        "check-jsonschema",
        "--schemafile",
        schema,
    ], "validator command mismatch"
    scene = validator[-1]
    root = GUIDE.parents[1]
    assert (root / schema).is_file(), "missing schema"
    assert (root / scene).is_file(), "missing scene"
    (association,) = json.loads(guide["scene-schema-editor"])["json.schemas"]
    assert association["url"] == f"./{schema}", "incorrect editor schema"
    assert any(
        fnmatch.fnmatch(scene, pattern) for pattern in association["fileMatch"]
    ), "editor glob misses scene"
    assert commands("scene-check") == [
        [
            "cargo",
            "run",
            "-p",
            "thysalion-world",
            "--example",
            "scene-check",
            "--",
            scene,
        ]
    ], "scene checker command mismatch"
    assert commands("demo-launch") == [
        ["make", "demo"],
        ["make", "demo", "DEMO=empty"],
    ], "demo commands differ"


@pytest.mark.parametrize("delimiter", ["~~~", "````"])
def test_fence_styles(delimiter: str) -> None:
    """Require markers for both Markdown fence styles."""
    body = f"{delimiter}sh\nmake demo\n{delimiter}"
    with pytest.raises(ValueError):
        examples(body)
    marked = f"<!-- tested-example: sample -->\n{body}"
    assert examples(marked) == {"sample": "make demo"}, "lost marked example"


@pytest.mark.parametrize(
    ("opening", "interior", "closing"),
    [
        ("````", "```", "````"),
        ("~~~", "```", "~~~"),
        ("````", "````sh", "````"),
        ("````", "```sh", "`````"),
        ("~~~", "~~~ trailing", "~~~~"),
    ],
)
def test_closing_fence(opening: str, interior: str, closing: str) -> None:
    """Only a matching delimiter of sufficient length can end the example."""
    body = f"before\n{interior}\nafter"
    marked = f"<!-- tested-example: sample -->\n{opening}text\n{body}\n{closing}"
    assert examples(marked) == {"sample": body}, "incorrect closing fence"
