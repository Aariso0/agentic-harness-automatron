import json
import pathlib
import sys

from PIL import Image

EXPECTED = {
    "idle": ("red", (255, 51, 102), "Idle"),
    "working": ("blue", (0, 192, 254), "Working"),
    "stopped": ("grey", (154, 154, 160), "Stopped"),
    "offline": ("grey", (154, 154, 160), "Harness offline"),
}


def pixel(image, box):
    x = int(box["x"] + box["width"] / 2)
    y = int(box["y"] + box["height"] / 2)
    return image.getpixel((x, y))


def main():
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/automatron-states")
    failures = []
    rows = []
    for state, (tone, colour, label) in EXPECTED.items():
        data = json.loads((root / f"{state}.json").read_text())
        image = Image.open(root / f"{state}.png").convert("RGB")
        if image.size != (680, 520):
            failures.append(f"{state}: screenshot is {image.size}, expected (680, 520)")
        dot = pixel(image, data["dotBox"])
        if data["tone"] != tone:
            failures.append(f"{state}: tone {data['tone']!r}, expected {tone!r}")
        if data["label"] != label:
            failures.append(f"{state}: label {data['label']!r}, expected {label!r}")
        if dot != colour:
            failures.append(f"{state}: the dot paints {dot}, expected {colour}")
        if data["overflow"] > 0:
            failures.append(f"{state}: the page scrolls by {data['overflow']}px")
        rows.append((state, data["tone"], data["brand"], data["dot"], dot, data["label"]))

    print(f"{'state':8} {'tone':6} {'brand':9} {'computed':18} {'painted':18} label")
    for state, tone, brand, computed, painted, label in rows:
        print(
            f"{state:8} {tone:6} {brand:9} {computed:18} "
            f"{'rgb' + str(painted):18} {label}"
        )

    if failures:
        print()
        for failure in failures:
            print(f"FAIL {failure}")
        return 1
    print()
    print(f"PASS four states painted and laid out; screenshots in {root}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
